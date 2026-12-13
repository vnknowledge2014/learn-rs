#![forbid(unsafe_code)]

use std::error::Error;
use std::fmt;

/// Độ dài tối thiểu của tiêu đề Ethernet II (6 byte MAC đích + 6 byte MAC nguồn + 2 byte EtherType).
pub const ETHERNET_HEADER_LEN: usize = 14;

/// Độ dài tối thiểu của tiêu đề IPv4 chuẩn khi IHL = 5 (5 * 4 = 20 byte).
pub const IPV4_MIN_HEADER_LEN: usize = 20;

/// Độ dài tối thiểu của tiêu đề TCP chuẩn khi Data Offset = 5 (5 * 4 = 20 byte).
pub const TCP_MIN_HEADER_LEN: usize = 20;

/// Độ dài cố định của tiêu đề UDP (8 byte).
pub const UDP_HEADER_LEN: usize = 8;

/// Ngưỡng tối thiểu của DOS header Windows để đọc trường `e_lfanew` tại offset `0x3C..0x40`.
pub const DOS_HEADER_MIN_LEN: usize = 64;

/// Độ dài mỗi bản ghi Section Header trong định dạng PE/COFF (`IMAGE_SECTION_HEADER`).
pub const PE_SECTION_HEADER_LEN: usize = 40;

/// Thứ tự byte dùng khi giải mã số nguyên nhiều byte từ vùng đệm nhị phân.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Endian {
    Little,
    Big,
}

/// Tập lỗi tường minh cho toàn bộ bộ phân tích gói tin mạng và tệp nhị phân ELF/PE.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    UnexpectedEof {
        context: &'static str,
        offset: usize,
        needed: usize,
        available: usize,
    },
    InvalidMagic {
        expected: &'static str,
        found: [u8; 4],
    },
    InvalidField {
        field: &'static str,
        value: u64,
        detail: &'static str,
    },
    MalformedLength {
        context: &'static str,
        declared: usize,
        actual: usize,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    UnsupportedProtocol {
        layer: &'static str,
        code: u16,
    },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEof {
                context,
                offset,
                needed,
                available,
            } => write!(
                f,
                "dữ liệu bị cắt cụt tại {context} (offset {offset}, cần {needed} byte, chỉ có {available} byte)"
            ),
            Self::InvalidMagic { expected, found } => write!(
                f,
                "magic bytes không hợp lệ: kỳ vọng {expected}, nhận được {:02X?}",
                found
            ),
            Self::InvalidField {
                field,
                value,
                detail,
            } => write!(
                f,
                "trường '{field}' không hợp lệ (giá trị {value}): {detail}"
            ),
            Self::MalformedLength {
                context,
                declared,
                actual,
            } => write!(
                f,
                "độ dài bất hợp lệ tại {context}: khai báo {declared} byte nhưng thực tế {actual} byte"
            ),
            Self::ArithmeticOverflow { context } => {
                write!(f, "tràn số học khi tính biên bộ nhớ tại {context}")
            }
            Self::UnsupportedProtocol { layer, code } => {
                write!(f, "giao thức không hỗ trợ ở {layer}: mã 0x{code:04X}")
            }
        }
    }
}

impl Error for ParseError {}

/// Kiểm tra an toàn và cắt lát `&'a [u8]` tại `[offset .. offset + len]`, chống tràn cộng số nguyên.
pub fn checked_slice<'a>(
    data: &'a [u8],
    offset: usize,
    len: usize,
    context: &'static str,
) -> Result<&'a [u8], ParseError> {
    let end = offset
        .checked_add(len)
        .ok_or(ParseError::ArithmeticOverflow { context })?;
    if end > data.len() {
        return Err(ParseError::UnexpectedEof {
            context,
            offset,
            needed: len,
            available: data.len().saturating_sub(offset),
        });
    }
    Ok(&data[offset..end])
}

/// Đọc số nguyên `u16` tại `offset` theo `endian` với kiểm tra biên đầy đủ.
pub fn read_u16_at(
    data: &[u8],
    offset: usize,
    endian: Endian,
    context: &'static str,
) -> Result<u16, ParseError> {
    let bytes: [u8; 2] = checked_slice(data, offset, 2, context)?
        .try_into()
        .expect("lát cắt đúng 2 byte");
    Ok(match endian {
        Endian::Little => u16::from_le_bytes(bytes),
        Endian::Big => u16::from_be_bytes(bytes),
    })
}

/// Đọc số nguyên `u32` tại `offset` theo `endian` với kiểm tra biên đầy đủ.
pub fn read_u32_at(
    data: &[u8],
    offset: usize,
    endian: Endian,
    context: &'static str,
) -> Result<u32, ParseError> {
    let bytes: [u8; 4] = checked_slice(data, offset, 4, context)?
        .try_into()
        .expect("lát cắt đúng 4 byte");
    Ok(match endian {
        Endian::Little => u32::from_le_bytes(bytes),
        Endian::Big => u32::from_be_bytes(bytes),
    })
}

/// Đọc số nguyên `u64` tại `offset` theo `endian` với kiểm tra biên đầy đủ.
pub fn read_u64_at(
    data: &[u8],
    offset: usize,
    endian: Endian,
    context: &'static str,
) -> Result<u64, ParseError> {
    let bytes: [u8; 8] = checked_slice(data, offset, 8, context)?
        .try_into()
        .expect("lát cắt đúng 8 byte");
    Ok(match endian {
        Endian::Little => u64::from_le_bytes(bytes),
        Endian::Big => u64::from_be_bytes(bytes),
    })
}

// ============================================================================
// TẦNG 1: PHÂN TÍCH GÓI TIN MẠNG KHÔNG SAO CHÉP (ZERO-COPY PACKET INSPECTION)
// ============================================================================

/// Giao thức đóng gói ở tầng liên kết dữ liệu (EtherType, 2 byte Big-Endian).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EtherType {
    Ipv4,
    Arp,
    Ipv6,
    Other(u16),
}

impl EtherType {
    pub fn from_raw(raw: u16) -> Self {
        match raw {
            0x0800 => Self::Ipv4,
            0x0806 => Self::Arp,
            0x86DD => Self::Ipv6,
            other => Self::Other(other),
        }
    }

    pub fn code(self) -> u16 {
        match self {
            Self::Ipv4 => 0x0800,
            Self::Arp => 0x0806,
            Self::Ipv6 => 0x86DD,
            Self::Other(code) => code,
        }
    }
}

/// Khung Ethernet II giải mã không sao chép (hỗ trợ tùy chọn 1 thẻ 802.1Q VLAN `0x8100`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EthernetFrame<'a> {
    pub dst_mac: [u8; 6],
    pub src_mac: [u8; 6],
    pub vlan_id: Option<u16>,
    pub ether_type: EtherType,
    pub payload: &'a [u8],
}

impl<'a> EthernetFrame<'a> {
    /// Giải mã khung Ethernet II trực tiếp từ lát cắt bộ đệm thẻ mạng.
    pub fn parse(raw: &'a [u8]) -> Result<Self, ParseError> {
        let base = checked_slice(raw, 0, ETHERNET_HEADER_LEN, "Ethernet II header")?;
        let mut dst_mac = [0u8; 6];
        let mut src_mac = [0u8; 6];
        dst_mac.copy_from_slice(&base[0..6]);
        src_mac.copy_from_slice(&base[6..12]);

        let raw_type = u16::from_be_bytes([base[12], base[13]]);
        if raw_type == 0x8100 {
            let vlan_ext = checked_slice(raw, 14, 4, "802.1Q VLAN tag")?;
            let tci = u16::from_be_bytes([vlan_ext[0], vlan_ext[1]]);
            let inner_type = u16::from_be_bytes([vlan_ext[2], vlan_ext[3]]);
            Ok(Self {
                dst_mac,
                src_mac,
                vlan_id: Some(tci & 0x0FFF),
                ether_type: EtherType::from_raw(inner_type),
                payload: &raw[18..],
            })
        } else {
            Ok(Self {
                dst_mac,
                src_mac,
                vlan_id: None,
                ether_type: EtherType::from_raw(raw_type),
                payload: &raw[14..],
            })
        }
    }
}

/// Giao thức tầng giao vận được mang bên trong gói tin IPv4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IpProtocol {
    Icmp,
    Tcp,
    Udp,
    Other(u8),
}

impl IpProtocol {
    pub fn from_raw(raw: u8) -> Self {
        match raw {
            1 => Self::Icmp,
            6 => Self::Tcp,
            17 => Self::Udp,
            other => Self::Other(other),
        }
    }
}

/// Tính tổng kiểm tra IPv4 (RFC 1071 — bù 1 trên từng từ 16-bit Big-Endian).
/// Khi tính trên tiêu đề có trường checksum nguyên vẹn, kết quả bằng `0`.
pub fn compute_ipv4_checksum(header: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let mut i = 0;
    while i + 1 < header.len() {
        let word = u16::from_be_bytes([header[i], header[i + 1]]) as u32;
        sum += word;
        i += 2;
    }
    if i < header.len() {
        sum += (header[i] as u32) << 8;
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

/// Xác minh tổng kiểm tra của tiêu đề IPv4 (đạt chuẩn RFC 1071 khi tổng bù 1 bằng `0`).
pub fn verify_ipv4_checksum(header: &[u8]) -> bool {
    !header.is_empty() && header.len() >= IPV4_MIN_HEADER_LEN && compute_ipv4_checksum(header) == 0
}

/// Gói tin IPv4 giải mã không sao chép; mọi tùy chọn và dữ liệu payload đều mượn trực tiếp `'a`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ipv4Packet<'a> {
    pub version: u8,
    pub ihl: u8,
    pub header_len: usize,
    pub dscp_ecn: u8,
    pub total_len: usize,
    pub identification: u16,
    pub flags: u8,
    pub fragment_offset: u16,
    pub ttl: u8,
    pub protocol: IpProtocol,
    pub header_checksum: u16,
    pub checksum_valid: bool,
    pub source_ip: [u8; 4],
    pub dest_ip: [u8; 4],
    pub options: &'a [u8],
    pub payload: &'a [u8],
}

impl<'a> Ipv4Packet<'a> {
    /// Phân tích tiêu đề IPv4 và cắt đúng phần `payload` từ `header_len..total_len`,
    /// tự động loại bỏ các byte đệm cuối khung do tầng Ethernet chèn vào.
    pub fn parse(raw: &'a [u8]) -> Result<Self, ParseError> {
        let min_hdr = checked_slice(raw, 0, IPV4_MIN_HEADER_LEN, "IPv4 fixed header")?;
        let version = (min_hdr[0] >> 4) & 0x0F;
        if version != 4 {
            return Err(ParseError::InvalidField {
                field: "IPv4.version",
                value: version as u64,
                detail: "phiên bản phải bằng 4",
            });
        }

        let ihl = min_hdr[0] & 0x0F;
        if ihl < 5 {
            return Err(ParseError::InvalidField {
                field: "IPv4.IHL",
                value: ihl as u64,
                detail: "IHL tối thiểu phải bằng 5 (20 byte) để không chồng payload lên tiêu đề",
            });
        }

        let header_len = (ihl as usize) * 4;
        if raw.len() < header_len {
            return Err(ParseError::UnexpectedEof {
                context: "IPv4 options header",
                offset: IPV4_MIN_HEADER_LEN,
                needed: header_len - IPV4_MIN_HEADER_LEN,
                available: raw.len() - IPV4_MIN_HEADER_LEN,
            });
        }

        let total_len = u16::from_be_bytes([min_hdr[2], min_hdr[3]]) as usize;
        if total_len < header_len {
            return Err(ParseError::MalformedLength {
                context: "IPv4 Total Length < IHL",
                declared: total_len,
                actual: header_len,
            });
        }
        if total_len > raw.len() {
            return Err(ParseError::MalformedLength {
                context: "IPv4 Total Length vượt quá kích thước bộ đệm",
                declared: total_len,
                actual: raw.len(),
            });
        }

        let dscp_ecn = min_hdr[1];
        let identification = u16::from_be_bytes([min_hdr[4], min_hdr[5]]);
        let flags = (min_hdr[6] >> 5) & 0x07;
        let fragment_offset = u16::from_be_bytes([min_hdr[6] & 0x1F, min_hdr[7]]);
        let ttl = min_hdr[8];
        let protocol = IpProtocol::from_raw(min_hdr[9]);
        let header_checksum = u16::from_be_bytes([min_hdr[10], min_hdr[11]]);
        let checksum_valid = verify_ipv4_checksum(&raw[0..header_len]);

        let mut source_ip = [0u8; 4];
        source_ip.copy_from_slice(&min_hdr[12..16]);
        let mut dest_ip = [0u8; 4];
        dest_ip.copy_from_slice(&min_hdr[16..20]);

        let options = &raw[IPV4_MIN_HEADER_LEN..header_len];
        let payload = &raw[header_len..total_len];

        Ok(Self {
            version,
            ihl,
            header_len,
            dscp_ecn,
            total_len,
            identification,
            flags,
            fragment_offset,
            ttl,
            protocol,
            header_checksum,
            checksum_valid,
            source_ip,
            dest_ip,
            options,
            payload,
        })
    }
}

/// Tập cờ điều khiển 8-bit trong tiêu đề TCP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TcpFlags {
    pub fin: bool,
    pub syn: bool,
    pub rst: bool,
    pub psh: bool,
    pub ack: bool,
    pub urg: bool,
    pub ece: bool,
    pub cwr: bool,
}

impl TcpFlags {
    pub fn from_byte(byte: u8) -> Self {
        Self {
            fin: (byte & 0x01) != 0,
            syn: (byte & 0x02) != 0,
            rst: (byte & 0x04) != 0,
            psh: (byte & 0x08) != 0,
            ack: (byte & 0x10) != 0,
            urg: (byte & 0x20) != 0,
            ece: (byte & 0x40) != 0,
            cwr: (byte & 0x80) != 0,
        }
    }

    pub fn format_label(&self) -> String {
        let mut names = Vec::new();
        if self.cwr {
            names.push("CWR");
        }
        if self.ece {
            names.push("ECE");
        }
        if self.urg {
            names.push("URG");
        }
        if self.ack {
            names.push("ACK");
        }
        if self.psh {
            names.push("PSH");
        }
        if self.rst {
            names.push("RST");
        }
        if self.syn {
            names.push("SYN");
        }
        if self.fin {
            names.push("FIN");
        }
        if names.is_empty() {
            "NONE".to_string()
        } else {
            names.join("|")
        }
    }
}

/// Phân đoạn TCP giải mã không sao chép.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TcpSegment<'a> {
    pub source_port: u16,
    pub dest_port: u16,
    pub seq_num: u32,
    pub ack_num: u32,
    pub data_offset_words: u8,
    pub header_len: usize,
    pub flags: TcpFlags,
    pub window_size: u16,
    pub checksum: u16,
    pub urgent_ptr: u16,
    pub options: &'a [u8],
    pub payload: &'a [u8],
}

impl<'a> TcpSegment<'a> {
    /// Phân tích tiêu đề TCP và mượn trực tiếp `options` cùng `payload` từ lát cắt gốc.
    pub fn parse(raw: &'a [u8]) -> Result<Self, ParseError> {
        let hdr = checked_slice(raw, 0, TCP_MIN_HEADER_LEN, "TCP fixed header")?;
        let data_offset_words = (hdr[12] >> 4) & 0x0F;
        if data_offset_words < 5 {
            return Err(ParseError::InvalidField {
                field: "TCP.data_offset",
                value: data_offset_words as u64,
                detail: "Data Offset tối thiểu phải bằng 5 (20 byte)",
            });
        }
        let header_len = (data_offset_words as usize) * 4;
        if raw.len() < header_len {
            return Err(ParseError::UnexpectedEof {
                context: "TCP options",
                offset: TCP_MIN_HEADER_LEN,
                needed: header_len - TCP_MIN_HEADER_LEN,
                available: raw.len() - TCP_MIN_HEADER_LEN,
            });
        }

        Ok(Self {
            source_port: u16::from_be_bytes([hdr[0], hdr[1]]),
            dest_port: u16::from_be_bytes([hdr[2], hdr[3]]),
            seq_num: u32::from_be_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]),
            ack_num: u32::from_be_bytes([hdr[8], hdr[9], hdr[10], hdr[11]]),
            data_offset_words,
            header_len,
            flags: TcpFlags::from_byte(hdr[13]),
            window_size: u16::from_be_bytes([hdr[14], hdr[15]]),
            checksum: u16::from_be_bytes([hdr[16], hdr[17]]),
            urgent_ptr: u16::from_be_bytes([hdr[18], hdr[19]]),
            options: &raw[TCP_MIN_HEADER_LEN..header_len],
            payload: &raw[header_len..],
        })
    }
}

/// Gói tin UDP giải mã không sao chép.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UdpDatagram<'a> {
    pub source_port: u16,
    pub dest_port: u16,
    pub declared_len: usize,
    pub checksum: u16,
    pub payload: &'a [u8],
}

impl<'a> UdpDatagram<'a> {
    /// Phân tích 8 byte tiêu đề UDP và kiểm chứng độ dài khai báo không vượt biên.
    pub fn parse(raw: &'a [u8]) -> Result<Self, ParseError> {
        let hdr = checked_slice(raw, 0, UDP_HEADER_LEN, "UDP header")?;
        let declared_len = u16::from_be_bytes([hdr[4], hdr[5]]) as usize;
        if declared_len < UDP_HEADER_LEN {
            return Err(ParseError::MalformedLength {
                context: "UDP Length < 8",
                declared: declared_len,
                actual: UDP_HEADER_LEN,
            });
        }
        if declared_len > raw.len() {
            return Err(ParseError::MalformedLength {
                context: "UDP Length vượt quá payload IP",
                declared: declared_len,
                actual: raw.len(),
            });
        }

        Ok(Self {
            source_port: u16::from_be_bytes([hdr[0], hdr[1]]),
            dest_port: u16::from_be_bytes([hdr[2], hdr[3]]),
            declared_len,
            checksum: u16::from_be_bytes([hdr[6], hdr[7]]),
            payload: &raw[UDP_HEADER_LEN..declared_len],
        })
    }
}

/// Tầng giao vận sau khi giải mã xong tầng Ethernet và IPv4.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportLayer<'a> {
    Tcp(TcpSegment<'a>),
    Udp(UdpDatagram<'a>),
    Raw(&'a [u8]),
}

/// Kết quả phân tích trọn vẹn một khung mạng từ Layer 2 -> Layer 3 -> Layer 4 không cấp phát Heap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectedPacket<'a> {
    pub ethernet: EthernetFrame<'a>,
    pub ipv4: Ipv4Packet<'a>,
    pub transport: TransportLayer<'a>,
}

/// Thực thi đường ống soi gói tin Zero-Copy hoàn chỉnh từ một mảng byte khung Ethernet II.
pub fn inspect_ethernet_ipv4(frame_bytes: &[u8]) -> Result<InspectedPacket<'_>, ParseError> {
    let ethernet = EthernetFrame::parse(frame_bytes)?;
    if ethernet.ether_type != EtherType::Ipv4 {
        return Err(ParseError::UnsupportedProtocol {
            layer: "Ethernet II",
            code: ethernet.ether_type.code(),
        });
    }
    let ipv4 = Ipv4Packet::parse(ethernet.payload)?;
    let transport = match ipv4.protocol {
        IpProtocol::Tcp => TransportLayer::Tcp(TcpSegment::parse(ipv4.payload)?),
        IpProtocol::Udp => TransportLayer::Udp(UdpDatagram::parse(ipv4.payload)?),
        IpProtocol::Icmp | IpProtocol::Other(_) => TransportLayer::Raw(ipv4.payload),
    };
    Ok(InspectedPacket {
        ethernet,
        ipv4,
        transport,
    })
}

/// Định dạng chuỗi địa chỉ MAC hoặc IPv4 để hiển thị báo cáo kiểm toán mạng.
pub fn format_mac(mac: &[u8; 6]) -> String {
    format!(
        "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
        mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]
    )
}

pub fn format_ipv4(ip: &[u8; 4]) -> String {
    format!("{}.{}.{}.{}", ip[0], ip[1], ip[2], ip[3])
}

// ============================================================================
// TẦNG 2: NHẬN DIỆN MAGIC BYTES & GIẢI MÃ TỆP NHỊ PHÂN ELF / PE
// ============================================================================

/// Kết quả nhận diện định dạng nhị phân thuần túy dựa trên Magic Bytes (không tin phần mở rộng tên tệp).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryKind {
    Elf,
    Pe,
    MachO,
    Unknown,
}

/// Dò nhanh loại tệp thực thi từ các byte đầu tiên để phát hiện tệp giả mạo đuôi mở rộng.
pub fn detect_binary_kind(data: &[u8]) -> BinaryKind {
    if data.len() >= 4 && data[0..4] == [0x7F, b'E', b'L', b'F'] {
        return BinaryKind::Elf;
    }
    if data.len() >= 4 {
        let m = [data[0], data[1], data[2], data[3]];
        if matches!(
            m,
            [0xFE, 0xED, 0xFA, 0xCE]
                | [0xCE, 0xFA, 0xED, 0xFE]
                | [0xFE, 0xED, 0xFA, 0xCF]
                | [0xCF, 0xFA, 0xED, 0xFE]
        ) {
            return BinaryKind::MachO;
        }
    }
    if PeFile::parse(data).is_ok() {
        return BinaryKind::Pe;
    }
    BinaryKind::Unknown
}

/// Lớp địa chỉ của tệp ELF (`EI_CLASS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElfClass {
    Elf32,
    Elf64,
}

impl ElfClass {
    pub fn header_size(self) -> usize {
        match self {
            Self::Elf32 => 52,
            Self::Elf64 => 64,
        }
    }

    pub fn phdr_min_size(self) -> usize {
        match self {
            Self::Elf32 => 32,
            Self::Elf64 => 56,
        }
    }
}

/// Phân loại tệp ELF (`e_type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElfType {
    None,
    Relocatable,
    Executable,
    SharedObject,
    Core,
    Other(u16),
}

impl ElfType {
    pub fn from_raw(raw: u16) -> Self {
        match raw {
            0 => Self::None,
            1 => Self::Relocatable,
            2 => Self::Executable,
            3 => Self::SharedObject,
            4 => Self::Core,
            other => Self::Other(other),
        }
    }
}

/// Kiến trúc tập lệnh đích (`e_machine` trong ELF hoặc `Machine` trong PE).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetArch {
    X86,
    Mips,
    PowerPc,
    Arm32,
    X86_64,
    AArch64,
    RiscV,
    Other(u16),
}

impl TargetArch {
    pub fn from_elf_machine(code: u16) -> Self {
        match code {
            0x03 => Self::X86,
            0x08 => Self::Mips,
            0x14 => Self::PowerPc,
            0x28 => Self::Arm32,
            0x3E => Self::X86_64,
            0xB7 => Self::AArch64,
            0xF3 => Self::RiscV,
            other => Self::Other(other),
        }
    }

    pub fn from_pe_machine(code: u16) -> Self {
        match code {
            0x014C => Self::X86,
            0x01C0 | 0x01C4 => Self::Arm32,
            0x8664 => Self::X86_64,
            0xAA64 => Self::AArch64,
            0x5032 | 0x5064 => Self::RiscV,
            other => Self::Other(other),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::X86 => "x86 (i386)",
            Self::Mips => "MIPS",
            Self::PowerPc => "PowerPC",
            Self::Arm32 => "ARM (32-bit)",
            Self::X86_64 => "x86-64 (AMD64)",
            Self::AArch64 => "AArch64 (ARM64)",
            Self::RiscV => "RISC-V",
            Self::Other(_) => "Kiến trúc khác",
        }
    }
}

/// Siêu dữ liệu tiêu đề chính của tệp ELF (`Elf32_Ehdr` / `Elf64_Ehdr`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElfHeader {
    pub class: ElfClass,
    pub endian: Endian,
    pub os_abi: u8,
    pub elf_type: ElfType,
    pub machine: TargetArch,
    pub entry_point: u64,
    pub phoff: u64,
    pub shoff: u64,
    pub phentsize: u16,
    pub phnum: u16,
    pub shentsize: u16,
    pub shnum: u16,
    pub shstrndx: u16,
}

/// Bản ghi Program Header của ELF (`Elf32_Phdr` / `Elf64_Phdr`) điều khiển ánh xạ bộ nhớ tiến trình.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElfProgramHeader {
    pub p_type: u32,
    pub flags: u32,
    pub offset: u64,
    pub vaddr: u64,
    pub filesz: u64,
    pub memsz: u64,
    pub align: u64,
}

impl ElfProgramHeader {
    /// Kiểm tra phân đoạn tải `PT_LOAD` (`p_type == 1`) có vi phạm chính sách `W^X` (vừa Ghi `0x2` vừa Thực thi `0x1`) hay không.
    pub fn is_wx_violation(&self) -> bool {
        self.p_type == 1 && (self.flags & 0x2) != 0 && (self.flags & 0x1) != 0
    }
}

/// Biểu diễn không sao chép của một tệp nhị phân Linux ELF đã kiểm chứng toàn bộ biên bảng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElfFile<'a> {
    pub header: ElfHeader,
    raw: &'a [u8],
}

/// Bộ lặp lười biếng không cấp phát Heap duyệt qua các Program Header trong `ElfFile`.
pub struct ElfPhdrIter<'a> {
    raw: &'a [u8],
    class: ElfClass,
    endian: Endian,
    cursor: usize,
    stride: usize,
    remaining: u16,
}

impl<'a> Iterator for ElfPhdrIter<'a> {
    type Item = ElfProgramHeader;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        let off = self.cursor;
        let e = self.endian;
        let item = match self.class {
            ElfClass::Elf32 => ElfProgramHeader {
                p_type: read_u32_at(self.raw, off, e, "phdr32.p_type").ok()?,
                offset: read_u32_at(self.raw, off + 4, e, "phdr32.p_offset").ok()? as u64,
                vaddr: read_u32_at(self.raw, off + 8, e, "phdr32.p_vaddr").ok()? as u64,
                filesz: read_u32_at(self.raw, off + 16, e, "phdr32.p_filesz").ok()? as u64,
                memsz: read_u32_at(self.raw, off + 20, e, "phdr32.p_memsz").ok()? as u64,
                flags: read_u32_at(self.raw, off + 24, e, "phdr32.p_flags").ok()?,
                align: read_u32_at(self.raw, off + 28, e, "phdr32.p_align").ok()? as u64,
            },
            ElfClass::Elf64 => ElfProgramHeader {
                p_type: read_u32_at(self.raw, off, e, "phdr64.p_type").ok()?,
                flags: read_u32_at(self.raw, off + 4, e, "phdr64.p_flags").ok()?,
                offset: read_u64_at(self.raw, off + 8, e, "phdr64.p_offset").ok()?,
                vaddr: read_u64_at(self.raw, off + 16, e, "phdr64.p_vaddr").ok()?,
                filesz: read_u64_at(self.raw, off + 32, e, "phdr64.p_filesz").ok()?,
                memsz: read_u64_at(self.raw, off + 40, e, "phdr64.p_memsz").ok()?,
                align: read_u64_at(self.raw, off + 48, e, "phdr64.p_align").ok()?,
            },
        };
        self.cursor += self.stride;
        self.remaining -= 1;
        Some(item)
    }
}

impl<'a> ElfFile<'a> {
    /// Phân tích tiêu đề ELF (hỗ trợ cả ELF32 và ELF64, cả Little-Endian và Big-Endian)
    /// và kiểm chứng an toàn biên cho bảng Program Header ngay tại thời điểm khởi tạo.
    pub fn parse(raw: &'a [u8]) -> Result<Self, ParseError> {
        let ident = checked_slice(raw, 0, 16, "ELF e_ident")?;
        if ident[0..4] != [0x7F, b'E', b'L', b'F'] {
            return Err(ParseError::InvalidMagic {
                expected: "\\x7FELF",
                found: [ident[0], ident[1], ident[2], ident[3]],
            });
        }

        let class = match ident[4] {
            1 => ElfClass::Elf32,
            2 => ElfClass::Elf64,
            other => {
                return Err(ParseError::InvalidField {
                    field: "ELF.EI_CLASS",
                    value: other as u64,
                    detail: "phải là 1 (ELFCLASS32) hoặc 2 (ELFCLASS64)",
                });
            }
        };

        let endian = match ident[5] {
            1 => Endian::Little,
            2 => Endian::Big,
            other => {
                return Err(ParseError::InvalidField {
                    field: "ELF.EI_DATA",
                    value: other as u64,
                    detail: "phải là 1 (Little-Endian) hoặc 2 (Big-Endian)",
                });
            }
        };

        if ident[6] != 1 {
            return Err(ParseError::InvalidField {
                field: "ELF.EI_VERSION",
                value: ident[6] as u64,
                detail: "EV_CURRENT phải bằng 1",
            });
        }

        let hdr_len = class.header_size();
        if raw.len() < hdr_len {
            return Err(ParseError::UnexpectedEof {
                context: "ELF header",
                offset: 16,
                needed: hdr_len - 16,
                available: raw.len() - 16,
            });
        }

        let elf_type = ElfType::from_raw(read_u16_at(raw, 16, endian, "ELF.e_type")?);
        let machine = TargetArch::from_elf_machine(read_u16_at(raw, 18, endian, "ELF.e_machine")?);
        let e_version = read_u32_at(raw, 20, endian, "ELF.e_version")?;
        if e_version != 1 {
            return Err(ParseError::InvalidField {
                field: "ELF.e_version",
                value: e_version as u64,
                detail: "phiên bản ELF chuẩn phải bằng 1",
            });
        }

        let (entry_point, phoff, shoff, phentsize, phnum, shentsize, shnum, shstrndx) = match class
        {
            ElfClass::Elf32 => (
                read_u32_at(raw, 24, endian, "ELF32.e_entry")? as u64,
                read_u32_at(raw, 28, endian, "ELF32.e_phoff")? as u64,
                read_u32_at(raw, 32, endian, "ELF32.e_shoff")? as u64,
                read_u16_at(raw, 42, endian, "ELF32.e_phentsize")?,
                read_u16_at(raw, 44, endian, "ELF32.e_phnum")?,
                read_u16_at(raw, 46, endian, "ELF32.e_shentsize")?,
                read_u16_at(raw, 48, endian, "ELF32.e_shnum")?,
                read_u16_at(raw, 50, endian, "ELF32.e_shstrndx")?,
            ),
            ElfClass::Elf64 => (
                read_u64_at(raw, 24, endian, "ELF64.e_entry")?,
                read_u64_at(raw, 32, endian, "ELF64.e_phoff")?,
                read_u64_at(raw, 40, endian, "ELF64.e_shoff")?,
                read_u16_at(raw, 54, endian, "ELF64.e_phentsize")?,
                read_u16_at(raw, 56, endian, "ELF64.e_phnum")?,
                read_u16_at(raw, 58, endian, "ELF64.e_shentsize")?,
                read_u16_at(raw, 60, endian, "ELF64.e_shnum")?,
                read_u16_at(raw, 62, endian, "ELF64.e_shstrndx")?,
            ),
        };

        if phnum > 0 {
            if (phentsize as usize) < class.phdr_min_size() {
                return Err(ParseError::InvalidField {
                    field: "ELF.e_phentsize",
                    value: phentsize as u64,
                    detail: "kích thước bản ghi Program Header nhỏ hơn chuẩn",
                });
            }
            let phoff_usize =
                usize::try_from(phoff).map_err(|_| ParseError::ArithmeticOverflow {
                    context: "ELF.e_phoff",
                })?;
            let table_bytes = (phnum as usize).checked_mul(phentsize as usize).ok_or(
                ParseError::ArithmeticOverflow {
                    context: "ELF Program Header table size",
                },
            )?;
            let _ = checked_slice(raw, phoff_usize, table_bytes, "ELF Program Header table")?;
        }

        Ok(Self {
            header: ElfHeader {
                class,
                endian,
                os_abi: ident[7],
                elf_type,
                machine,
                entry_point,
                phoff,
                shoff,
                phentsize,
                phnum,
                shentsize,
                shnum,
                shstrndx,
            },
            raw,
        })
    }

    /// Trả về bộ lặp không sao chép duyệt qua mọi Program Header đã được kiểm biên.
    pub fn program_headers(&self) -> ElfPhdrIter<'a> {
        ElfPhdrIter {
            raw: self.raw,
            class: self.header.class,
            endian: self.header.endian,
            cursor: self.header.phoff as usize,
            stride: self.header.phentsize as usize,
            remaining: self.header.phnum,
        }
    }

    /// Trả về lát cắt `&'a [u8]` của dữ liệu phân đoạn trong tệp (Zero-Copy).
    pub fn segment_bytes(&self, phdr: &ElfProgramHeader) -> Result<&'a [u8], ParseError> {
        let offset = usize::try_from(phdr.offset).map_err(|_| ParseError::ArithmeticOverflow {
            context: "ELF segment offset",
        })?;
        let filesz = usize::try_from(phdr.filesz).map_err(|_| ParseError::ArithmeticOverflow {
            context: "ELF segment filesz",
        })?;
        checked_slice(self.raw, offset, filesz, "ELF segment bytes")
    }
}

/// Định dạng nhánh PE Optional Header (`PE32` = 32-bit `0x010B`, `PE32+` = 64-bit `0x020B`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeFormat {
    Pe32,
    Pe32Plus,
}

/// Siêu dữ liệu tổng hợp của tệp thực thi Windows PE/COFF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeHeader {
    pub e_lfanew: u32,
    pub machine: TargetArch,
    pub number_of_sections: u16,
    pub timestamp: u32,
    pub size_of_optional_header: u16,
    pub characteristics: u16,
    pub format: PeFormat,
    pub entry_point_rva: u32,
    pub image_base: u64,
    pub subsystem: Option<u16>,
    pub sections_offset: usize,
}

impl PeHeader {
    pub fn is_dll(&self) -> bool {
        (self.characteristics & 0x2000) != 0
    }
}

/// Bản ghi Section Header trong tệp Windows PE (`IMAGE_SECTION_HEADER`, 40 byte),
/// tên section được mượn trực tiếp dạng lát cắt `&'a [u8]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeSectionHeader<'a> {
    pub raw_name: &'a [u8],
    pub virtual_size: u32,
    pub virtual_address: u32,
    pub size_of_raw_data: u32,
    pub pointer_to_raw_data: u32,
    pub characteristics: u32,
}

impl<'a> PeSectionHeader<'a> {
    /// Trích tên section hợp lệ UTF-8 (cắt byte đệm `\0` ở cuối) mà không cấp phát Heap.
    /// Chú ý lifetime trả về là `'a` (của tệp gốc), không bị trói vào `&self` tạm thời.
    pub fn name_str(&self) -> &'a str {
        let end = self
            .raw_name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(self.raw_name.len());
        std::str::from_utf8(&self.raw_name[..end]).unwrap_or("<non-utf8>")
    }

    /// Kiểm tra section có bật đồng thời cờ Ghi (`0x8000_0000`) và Thực thi (`0x2000_0000`) — dấu hiệu packer/shellcode.
    pub fn is_wx_violation(&self) -> bool {
        (self.characteristics & 0x8000_0000) != 0 && (self.characteristics & 0x2000_0000) != 0
    }
}

/// Biểu diễn không sao chép của một tệp thực thi Windows PE đã kiểm chứng cấu trúc DOS/COFF/Optional/Sections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeFile<'a> {
    pub header: PeHeader,
    raw: &'a [u8],
}

/// Bộ lặp không cấp phát Heap duyệt qua các Section Header của `PeFile`.
pub struct PeSectionIter<'a> {
    raw: &'a [u8],
    cursor: usize,
    remaining: u16,
}

impl<'a> Iterator for PeSectionIter<'a> {
    type Item = PeSectionHeader<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        let off = self.cursor;
        let raw_name = checked_slice(self.raw, off, 8, "PE section.Name").ok()?;
        let item = PeSectionHeader {
            raw_name,
            virtual_size: read_u32_at(self.raw, off + 8, Endian::Little, "PE section.VirtualSize")
                .ok()?,
            virtual_address: read_u32_at(
                self.raw,
                off + 12,
                Endian::Little,
                "PE section.VirtualAddress",
            )
            .ok()?,
            size_of_raw_data: read_u32_at(
                self.raw,
                off + 16,
                Endian::Little,
                "PE section.SizeOfRawData",
            )
            .ok()?,
            pointer_to_raw_data: read_u32_at(
                self.raw,
                off + 20,
                Endian::Little,
                "PE section.PointerToRawData",
            )
            .ok()?,
            characteristics: read_u32_at(
                self.raw,
                off + 36,
                Endian::Little,
                "PE section.Characteristics",
            )
            .ok()?,
        };
        self.cursor += PE_SECTION_HEADER_LEN;
        self.remaining -= 1;
        Some(item)
    }
}

impl<'a> PeFile<'a> {
    /// Phân tích tệp Windows PE: kiểm tra chữ ký `"MZ"`, giải mã con trỏ `e_lfanew` có chống tràn số,
    /// xác nhận `"PE\0\0"`, COFF Header, Optional Header (`PE32`/`PE32+`) và biên bảng Section.
    pub fn parse(raw: &'a [u8]) -> Result<Self, ParseError> {
        let dos = checked_slice(raw, 0, DOS_HEADER_MIN_LEN, "DOS header")?;
        if dos[0..2] != *b"MZ" {
            return Err(ParseError::InvalidMagic {
                expected: "MZ",
                found: [dos[0], dos[1], dos[2], dos[3]],
            });
        }

        let e_lfanew = read_u32_at(dos, 0x3C, Endian::Little, "DOS.e_lfanew")?;
        let pe_off = e_lfanew as usize;
        if pe_off < DOS_HEADER_MIN_LEN {
            return Err(ParseError::InvalidField {
                field: "DOS.e_lfanew",
                value: e_lfanew as u64,
                detail: "e_lfanew không được trỏ ngược vào bên trong DOS header (< 64)",
            });
        }

        let sig = checked_slice(raw, pe_off, 4, "PE signature")?;
        if sig != b"PE\0\0" {
            return Err(ParseError::InvalidMagic {
                expected: "PE\\0\\0",
                found: [sig[0], sig[1], sig[2], sig[3]],
            });
        }

        let coff_off = pe_off
            .checked_add(4)
            .ok_or(ParseError::ArithmeticOverflow {
                context: "PE COFF header offset",
            })?;
        let _ = checked_slice(raw, coff_off, 20, "PE COFF header")?;

        let machine = TargetArch::from_pe_machine(read_u16_at(
            raw,
            coff_off,
            Endian::Little,
            "COFF.Machine",
        )?);
        let number_of_sections =
            read_u16_at(raw, coff_off + 2, Endian::Little, "COFF.NumberOfSections")?;
        let timestamp = read_u32_at(raw, coff_off + 4, Endian::Little, "COFF.TimeDateStamp")?;
        let size_of_optional_header = read_u16_at(
            raw,
            coff_off + 16,
            Endian::Little,
            "COFF.SizeOfOptionalHeader",
        )?;
        let characteristics =
            read_u16_at(raw, coff_off + 18, Endian::Little, "COFF.Characteristics")?;

        let opt_off = coff_off
            .checked_add(20)
            .ok_or(ParseError::ArithmeticOverflow {
                context: "PE Optional header offset",
            })?;
        let opt_len = size_of_optional_header as usize;
        let _ = checked_slice(raw, opt_off, opt_len, "PE Optional header")?;

        let magic = read_u16_at(raw, opt_off, Endian::Little, "OptionalHeader.Magic")?;
        let (format, min_opt_for_base) = match magic {
            0x010B => (PeFormat::Pe32, 32usize),
            0x020B => (PeFormat::Pe32Plus, 32usize),
            other => {
                return Err(ParseError::InvalidField {
                    field: "OptionalHeader.Magic",
                    value: other as u64,
                    detail: "phải là 0x010B (PE32) hoặc 0x020B (PE32+)",
                });
            }
        };

        if opt_len < min_opt_for_base {
            return Err(ParseError::MalformedLength {
                context: "PE Optional Header quá ngắn cho ImageBase",
                declared: opt_len,
                actual: min_opt_for_base,
            });
        }

        let entry_point_rva = read_u32_at(
            raw,
            opt_off + 16,
            Endian::Little,
            "OptionalHeader.AddressOfEntryPoint",
        )?;
        let image_base = match format {
            PeFormat::Pe32 => read_u32_at(
                raw,
                opt_off + 28,
                Endian::Little,
                "OptionalHeader32.ImageBase",
            )? as u64,
            PeFormat::Pe32Plus => read_u64_at(
                raw,
                opt_off + 24,
                Endian::Little,
                "OptionalHeader64.ImageBase",
            )?,
        };
        let subsystem = if opt_len >= 70 {
            Some(read_u16_at(
                raw,
                opt_off + 68,
                Endian::Little,
                "OptionalHeader.Subsystem",
            )?)
        } else {
            None
        };

        let sections_offset =
            opt_off
                .checked_add(opt_len)
                .ok_or(ParseError::ArithmeticOverflow {
                    context: "PE Section Table offset",
                })?;
        let section_table_bytes = (number_of_sections as usize)
            .checked_mul(PE_SECTION_HEADER_LEN)
            .ok_or(ParseError::ArithmeticOverflow {
                context: "PE Section Table size",
            })?;
        let _ = checked_slice(
            raw,
            sections_offset,
            section_table_bytes,
            "PE Section Table",
        )?;

        Ok(Self {
            header: PeHeader {
                e_lfanew,
                machine,
                number_of_sections,
                timestamp,
                size_of_optional_header,
                characteristics,
                format,
                entry_point_rva,
                image_base,
                subsystem,
                sections_offset,
            },
            raw,
        })
    }

    /// Trả về bộ lặp không sao chép duyệt qua từng Section Header.
    pub fn sections(&self) -> PeSectionIter<'a> {
        PeSectionIter {
            raw: self.raw,
            cursor: self.header.sections_offset,
            remaining: self.header.number_of_sections,
        }
    }

    /// Trả về lát cắt `&'a [u8]` chứa dữ liệu thô trên đĩa của một Section (Zero-Copy).
    pub fn section_bytes(&self, sec: &PeSectionHeader<'a>) -> Result<&'a [u8], ParseError> {
        checked_slice(
            self.raw,
            sec.pointer_to_raw_data as usize,
            sec.size_of_raw_data as usize,
            "PE section raw bytes",
        )
    }

    /// Ánh xạ địa chỉ ảo tương đối (RVA) sang offset thực tế trong tệp dựa trên bảng Section.
    pub fn rva_to_file_offset(&self, rva: u32) -> Option<usize> {
        for sec in self.sections() {
            let span = sec.virtual_size.max(sec.size_of_raw_data);
            let end_rva = sec.virtual_address.saturating_add(span);
            if rva >= sec.virtual_address && rva < end_rva {
                let delta = rva - sec.virtual_address;
                if delta < sec.size_of_raw_data {
                    return Some((sec.pointer_to_raw_data as usize) + (delta as usize));
                }
            }
        }
        None
    }
}

/// Xuất báo cáo kiểm toán nhanh cho gói tin hoặc tệp nhị phân bằng bộ phân tích ch41.
pub fn summarize_inspection(frame_bytes: &[u8], elf_bytes: &[u8], pe_bytes: &[u8]) -> String {
    let mut out = String::new();
    match inspect_ethernet_ipv4(frame_bytes) {
        Ok(pkt) => {
            out.push_str(&format!(
                "[NET] {} -> {} | VLAN={:?} | IPv4 {} -> {} (TTL={}, IHL={}, ChecksumOK={})\n",
                format_mac(&pkt.ethernet.src_mac),
                format_mac(&pkt.ethernet.dst_mac),
                pkt.ethernet.vlan_id,
                format_ipv4(&pkt.ipv4.source_ip),
                format_ipv4(&pkt.ipv4.dest_ip),
                pkt.ipv4.ttl,
                pkt.ipv4.ihl,
                pkt.ipv4.checksum_valid,
            ));
            match &pkt.transport {
                TransportLayer::Tcp(tcp) => out.push_str(&format!(
                    "      TCP {}:{} -> {} (Flags={}, PayloadLen={})\n",
                    tcp.source_port,
                    tcp.dest_port,
                    tcp.seq_num,
                    tcp.flags.format_label(),
                    tcp.payload.len()
                )),
                TransportLayer::Udp(udp) => out.push_str(&format!(
                    "      UDP {} -> {} (Len={}, PayloadLen={})\n",
                    udp.source_port,
                    udp.dest_port,
                    udp.declared_len,
                    udp.payload.len()
                )),
                TransportLayer::Raw(raw) => {
                    out.push_str(&format!("      L4 Raw ({} byte)\n", raw.len()));
                }
            }
        }
        Err(err) => out.push_str(&format!("[NET] Lỗi phân tích: {err}\n")),
    }

    out.push_str(&format!(
        "[MAGIC] elf_sample={:?}, pe_sample={:?}\n",
        detect_binary_kind(elf_bytes),
        detect_binary_kind(pe_bytes)
    ));

    if let Ok(elf) = ElfFile::parse(elf_bytes) {
        let wx_count = elf
            .program_headers()
            .filter(ElfProgramHeader::is_wx_violation)
            .count();
        out.push_str(&format!(
            "[ELF] {:?} | {:?} | {:?} | {} | Entry=0x{:X} | PHDRs={} | W^X_Violations={}\n",
            elf.header.class,
            elf.header.endian,
            elf.header.elf_type,
            elf.header.machine.label(),
            elf.header.entry_point,
            elf.header.phnum,
            wx_count
        ));
    }

    if let Ok(pe) = PeFile::parse(pe_bytes) {
        let sec_names: Vec<&str> = pe.sections().map(|s| s.name_str()).collect();
        let entry_file_off = pe.rva_to_file_offset(pe.header.entry_point_rva);
        out.push_str(&format!(
            "[PE]  {:?} | {} | DLL={} | Base=0x{:X} | EntryRVA=0x{:X} (FileOff={:?}) | Sections={:?}\n",
            pe.header.format,
            pe.header.machine.label(),
            pe.header.is_dll(),
            pe.header.image_base,
            pe.header.entry_point_rva,
            entry_file_off,
            sec_names
        ));
    }
    out
}

fn build_demo_ethernet_ipv4_tcp() -> Vec<u8> {
    let mut frame = Vec::new();
    // Layer 2: Ethernet II + 802.1Q VLAN 100
    frame.extend_from_slice(&[0x00, 0x11, 0x22, 0x33, 0x44, 0x55]); // Dst MAC
    frame.extend_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF]); // Src MAC
    frame.extend_from_slice(&0x8100u16.to_be_bytes()); // 802.1Q TPID
    frame.extend_from_slice(&100u16.to_be_bytes()); // VLAN ID = 100
    frame.extend_from_slice(&0x0800u16.to_be_bytes()); // Inner EtherType: IPv4

    // Layer 3: IPv4 (IHL=5 -> 20B) + Layer 4: TCP (20B) + Payload ("GET /") = 45B
    let mut ip = [
        0x45, 0x00, 0x00, 45, // Ver=4, IHL=5, TotalLen=45
        0x1C, 0x7B, 0x40, 0x00, // ID, DF flag
        64, 6, 0x00, 0x00, // TTL=64, Proto=TCP(6), Checksum=0 tạm thời
        192, 168, 1, 100, // Src IP
        10, 0, 0, 1, // Dst IP
    ];
    let csum = compute_ipv4_checksum(&ip);
    ip[10..12].copy_from_slice(&csum.to_be_bytes());
    frame.extend_from_slice(&ip);

    // Layer 4: TCP (Src=51515, Dst=443, PSH|ACK, DataOffset=5)
    let mut tcp = [0u8; 20];
    tcp[0..2].copy_from_slice(&51515u16.to_be_bytes());
    tcp[2..4].copy_from_slice(&443u16.to_be_bytes());
    tcp[4..8].copy_from_slice(&0x1122_3344u32.to_be_bytes());
    tcp[8..12].copy_from_slice(&0x5566_7788u32.to_be_bytes());
    tcp[12] = 5 << 4;
    tcp[13] = 0x18; // PSH | ACK
    tcp[14..16].copy_from_slice(&64240u16.to_be_bytes());
    frame.extend_from_slice(&tcp);
    frame.extend_from_slice(b"GET /");

    // Đệm cuối khung Ethernet (Padding) để minh họa IPv4 cắt đúng TotalLen mà bỏ phần đệm.
    frame.extend_from_slice(&[0u8; 8]);
    frame
}

fn build_demo_elf64() -> Vec<u8> {
    let mut buf = vec![0u8; 64 + 56 + 8];
    buf[0..4].copy_from_slice(&[0x7F, b'E', b'L', b'F']);
    buf[4] = 2; // ELFCLASS64
    buf[5] = 1; // ELFDATA2LSB
    buf[6] = 1; // EV_CURRENT
    buf[16..18].copy_from_slice(&2u16.to_le_bytes()); // ET_EXEC
    buf[18..20].copy_from_slice(&0x3Eu16.to_le_bytes()); // x86-64
    buf[20..24].copy_from_slice(&1u32.to_le_bytes()); // e_version
    buf[24..32].copy_from_slice(&0x0040_1000u64.to_le_bytes()); // e_entry
    buf[32..40].copy_from_slice(&64u64.to_le_bytes()); // e_phoff
    buf[54..56].copy_from_slice(&56u16.to_le_bytes()); // e_phentsize
    buf[56..58].copy_from_slice(&1u16.to_le_bytes()); // e_phnum

    // 1 PT_LOAD segment tại offset 64 (flags = PF_R | PF_X = 5 -> không vi phạm W^X)
    let p = 64;
    buf[p..p + 4].copy_from_slice(&1u32.to_le_bytes()); // PT_LOAD
    buf[p + 4..p + 8].copy_from_slice(&5u32.to_le_bytes()); // R+X
    buf[p + 8..p + 16].copy_from_slice(&120u64.to_le_bytes()); // p_offset
    buf[p + 16..p + 24].copy_from_slice(&0x0040_1000u64.to_le_bytes()); // p_vaddr
    buf[p + 32..p + 40].copy_from_slice(&8u64.to_le_bytes()); // p_filesz
    buf[p + 40..p + 48].copy_from_slice(&8u64.to_le_bytes()); // p_memsz
    buf[120..128].copy_from_slice(b"\x90\x90\xC3\x00\x00\x00\x00\x00");
    buf
}

fn build_demo_pe32_plus() -> Vec<u8> {
    // DOS (64B) + PE sig (4B) + COFF (20B) + OptHdr (112B) + 1 Section (40B) + RawCode (16B) = 256B
    let mut buf = vec![0u8; 256];
    buf[0..2].copy_from_slice(b"MZ");
    buf[0x3C..0x40].copy_from_slice(&0x40u32.to_le_bytes());

    let pe = 0x40;
    buf[pe..pe + 4].copy_from_slice(b"PE\0\0");
    let coff = pe + 4;
    buf[coff..coff + 2].copy_from_slice(&0x8664u16.to_le_bytes()); // AMD64
    buf[coff + 2..coff + 4].copy_from_slice(&1u16.to_le_bytes()); // 1 section
    buf[coff + 16..coff + 18].copy_from_slice(&112u16.to_le_bytes()); // SizeOfOptionalHeader
    buf[coff + 18..coff + 20].copy_from_slice(&0x0022u16.to_le_bytes()); // EXECUTABLE | LARGE_ADDR

    let opt = coff + 20;
    buf[opt..opt + 2].copy_from_slice(&0x020Bu16.to_le_bytes()); // PE32+
    buf[opt + 16..opt + 20].copy_from_slice(&0x1000u32.to_le_bytes()); // EntryRVA = 0x1000
    buf[opt + 24..opt + 32].copy_from_slice(&0x0001_4000_0000u64.to_le_bytes()); // ImageBase
    buf[opt + 68..opt + 70].copy_from_slice(&3u16.to_le_bytes()); // Console CUI

    let sec = opt + 112;
    buf[sec..sec + 8].copy_from_slice(b".text\0\0\0");
    buf[sec + 8..sec + 12].copy_from_slice(&16u32.to_le_bytes()); // VirtualSize
    buf[sec + 12..sec + 16].copy_from_slice(&0x1000u32.to_le_bytes()); // VirtualAddress
    buf[sec + 16..sec + 20].copy_from_slice(&16u32.to_le_bytes()); // SizeOfRawData
    buf[sec + 20..sec + 24].copy_from_slice(&240u32.to_le_bytes()); // PointerToRawData
    buf[sec + 36..sec + 40].copy_from_slice(&0x6000_0020u32.to_le_bytes()); // CNT_CODE | R | X
    buf[240..244].copy_from_slice(&[0x48, 0x31, 0xC0, 0xC3]); // xor rax, rax; ret
    buf
}

fn main() {
    println!("=========================================================================");
    println!("   PHÂN TÍCH GÓI TIN ZERO-COPY & GIẢI MÃ TỆP NHỊ PHÂN ELF/PE (RUST 2024) ");
    println!("=========================================================================");

    let net_frame = build_demo_ethernet_ipv4_tcp();
    let elf_bin = build_demo_elf64();
    let pe_bin = build_demo_pe32_plus();

    let summary = summarize_inspection(&net_frame, &elf_bin, &pe_bin);
    print!("{summary}");

    let inspected = inspect_ethernet_ipv4(&net_frame).expect("gói tin mẫu hợp lệ");
    if let TransportLayer::Tcp(tcp) = inspected.transport {
        let base_ptr = net_frame.as_ptr() as usize;
        let payload_ptr = tcp.payload.as_ptr() as usize;
        println!(
            "[ZERO-COPY] Offset payload trong vùng đệm gốc = {} byte (0 byte cấp phát Heap!)",
            payload_ptr - base_ptr
        );
    }

    if let Ok(elf) = ElfFile::parse(&elf_bin)
        && let Some(phdr) = elf.program_headers().next()
        && let Ok(seg) = elf.segment_bytes(&phdr)
    {
        println!(
            "[ELF-SEG]   PT_LOAD đầu tiên: vaddr=0x{:X}, {} byte đầu={:02X?}",
            phdr.vaddr,
            seg.len(),
            &seg[..4]
        );
    }

    if let Ok(pe) = PeFile::parse(&pe_bin)
        && let Some(sec) = pe.sections().next()
        && let Ok(code) = pe.section_bytes(&sec)
    {
        println!(
            "[PE-SEC]    Section '{}': RVA=0x{:X}, {} byte đầu={:02X?}",
            sec.name_str(),
            sec.virtual_address,
            code.len(),
            &code[..4]
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ipv4_packet(ihl: u8, total_len: u16, proto: u8, payload: &[u8]) -> Vec<u8> {
        let hdr_len = (ihl as usize).max(5) * 4;
        let mut p = vec![0u8; hdr_len];
        p[0] = 0x40 | (ihl & 0x0F);
        p[2..4].copy_from_slice(&total_len.to_be_bytes());
        p[8] = 64;
        p[9] = proto;
        p[12..16].copy_from_slice(&[10, 0, 0, 1]);
        p[16..20].copy_from_slice(&[10, 0, 0, 2]);
        let csum = compute_ipv4_checksum(&p[..hdr_len]);
        p[10..12].copy_from_slice(&csum.to_be_bytes());
        p.extend_from_slice(payload);
        p
    }

    fn wrap_ethernet(ether_type: u16, vlan: Option<u16>, inner: &[u8]) -> Vec<u8> {
        let mut frame = Vec::new();
        frame.extend_from_slice(&[0x10, 0x20, 0x30, 0x40, 0x50, 0x60]);
        frame.extend_from_slice(&[0x01, 0x02, 0x03, 0x04, 0x05, 0x06]);
        if let Some(vid) = vlan {
            frame.extend_from_slice(&0x8100u16.to_be_bytes());
            frame.extend_from_slice(&vid.to_be_bytes());
        }
        frame.extend_from_slice(&ether_type.to_be_bytes());
        frame.extend_from_slice(inner);
        frame
    }

    fn make_elf_raw(class: u8, data: u8, len: usize) -> Vec<u8> {
        let mut v = vec![0u8; len];
        v[0..4].copy_from_slice(&[0x7F, b'E', b'L', b'F']);
        v[4] = class;
        v[5] = data;
        v[6] = 1;
        if len >= 24 {
            match data {
                1 => v[20..24].copy_from_slice(&1u32.to_le_bytes()),
                2 => v[20..24].copy_from_slice(&1u32.to_be_bytes()),
                _ => {}
            }
        }
        v
    }

    #[test]
    fn ethernet_plain_and_vlan_zero_copy_slicing() {
        let raw_plain = wrap_ethernet(0x0800, None, b"hello");
        let eth_plain = EthernetFrame::parse(&raw_plain).unwrap();
        assert_eq!(eth_plain.vlan_id, None);
        assert_eq!(eth_plain.ether_type, EtherType::Ipv4);
        assert_eq!(eth_plain.payload, b"hello");
        assert_eq!(
            eth_plain.payload.as_ptr() as usize - raw_plain.as_ptr() as usize,
            14
        );

        let raw_vlan = wrap_ethernet(0x86DD, Some(0xF000 | 42), b"v6data");
        let eth_vlan = EthernetFrame::parse(&raw_vlan).unwrap();
        assert_eq!(eth_vlan.vlan_id, Some(42));
        assert_eq!(eth_vlan.ether_type, EtherType::Ipv6);
        assert_eq!(eth_vlan.payload, b"v6data");
        assert_eq!(
            eth_vlan.payload.as_ptr() as usize - raw_vlan.as_ptr() as usize,
            18
        );
    }

    #[test]
    fn ethernet_rejects_short_frame_or_truncated_vlan() {
        assert!(matches!(
            EthernetFrame::parse(&[0u8; 13]),
            Err(ParseError::UnexpectedEof { .. })
        ));
        let short_vlan = wrap_ethernet(0x8100, None, &[0x00, 0x01]);
        assert!(matches!(
            EthernetFrame::parse(&short_vlan),
            Err(ParseError::UnexpectedEof { .. })
        ));
    }

    #[test]
    fn ipv4_parses_options_verifies_checksum_and_strips_padding() {
        let mut pkt = make_ipv4_packet(6, 27, 17, b"abc");
        // Bơm thêm phần đệm Ethernet cuối khung.
        pkt.resize(46, 0xAA);
        let parsed = Ipv4Packet::parse(&pkt).unwrap();
        assert_eq!(parsed.header_len, 24);
        assert_eq!(parsed.options.len(), 4);
        assert!(parsed.checksum_valid);
        assert_eq!(parsed.payload, b"abc");

        // Lật 1 bit trong tiêu đề -> checksum phải báo sai nhưng parser không panic.
        pkt[8] ^= 0x01;
        let corrupted = Ipv4Packet::parse(&pkt).unwrap();
        assert!(!corrupted.checksum_valid);
    }

    #[test]
    fn ipv4_rejects_bad_version_ihl_and_length_mismatches() {
        let mut bad_ver = make_ipv4_packet(5, 20, 6, &[]);
        bad_ver[0] = 0x65; // IPv6 thay vì IPv4
        assert!(matches!(
            Ipv4Packet::parse(&bad_ver),
            Err(ParseError::InvalidField {
                field: "IPv4.version",
                ..
            })
        ));

        for ihl in 0..5 {
            let mut p = vec![0u8; 24];
            p[0] = 0x40 | ihl;
            p[2..4].copy_from_slice(&24u16.to_be_bytes());
            assert!(matches!(
                Ipv4Packet::parse(&p),
                Err(ParseError::InvalidField {
                    field: "IPv4.IHL",
                    ..
                })
            ));
        }

        assert!(matches!(
            Ipv4Packet::parse(&make_ipv4_packet(5, 19, 6, &[])),
            Err(ParseError::MalformedLength { .. })
        ));
        assert!(matches!(
            Ipv4Packet::parse(&make_ipv4_packet(5, 100, 6, b"hi")),
            Err(ParseError::MalformedLength { .. })
        ));
    }

    #[test]
    fn tcp_parses_flags_options_and_rejects_bad_data_offset() {
        let mut tcp = vec![0u8; 24]; // data_offset = 6 (24 byte)
        tcp[0..2].copy_from_slice(&12345u16.to_be_bytes());
        tcp[2..4].copy_from_slice(&443u16.to_be_bytes());
        tcp[4..8].copy_from_slice(&0x0102_0304u32.to_be_bytes());
        tcp[12] = 6 << 4;
        tcp[13] = 0x12; // SYN | ACK
        tcp[20..24].copy_from_slice(&[2, 4, 5, 0xB4]); // MSS option
        tcp.extend_from_slice(b"TLS");

        let seg = TcpSegment::parse(&tcp).unwrap();
        assert_eq!(seg.source_port, 12345);
        assert_eq!(seg.dest_port, 443);
        assert!(seg.flags.syn && seg.flags.ack && !seg.flags.rst);
        assert_eq!(seg.flags.format_label(), "ACK|SYN");
        assert_eq!(seg.options, &[2, 4, 5, 0xB4]);
        assert_eq!(seg.payload, b"TLS");

        tcp[12] = 4 << 4; // Data Offset < 5 bất hợp pháp
        assert!(matches!(
            TcpSegment::parse(&tcp),
            Err(ParseError::InvalidField {
                field: "TCP.data_offset",
                ..
            })
        ));
    }

    #[test]
    fn udp_parses_datagram_and_rejects_invalid_lengths() {
        let mut udp = vec![0u8; 12];
        udp[0..2].copy_from_slice(&5353u16.to_be_bytes());
        udp[2..4].copy_from_slice(&53u16.to_be_bytes());
        udp[4..6].copy_from_slice(&11u16.to_be_bytes()); // payload 3 byte, bỏ qua byte thứ 12
        udp[8..11].copy_from_slice(b"DNS");

        let dgram = UdpDatagram::parse(&udp).unwrap();
        assert_eq!(dgram.source_port, 5353);
        assert_eq!(dgram.dest_port, 53);
        assert_eq!(dgram.payload, b"DNS");

        udp[4..6].copy_from_slice(&7u16.to_be_bytes()); // < 8
        assert!(matches!(
            UdpDatagram::parse(&udp),
            Err(ParseError::MalformedLength { .. })
        ));
        udp[4..6].copy_from_slice(&99u16.to_be_bytes()); // > raw.len()
        assert!(matches!(
            UdpDatagram::parse(&udp),
            Err(ParseError::MalformedLength { .. })
        ));
    }

    #[test]
    fn full_pipeline_zero_copy_pointer_provenance_on_ethernet_ipv4_tcp() {
        let frame = build_demo_ethernet_ipv4_tcp();
        let inspected = inspect_ethernet_ipv4(&frame).unwrap();
        assert_eq!(inspected.ethernet.vlan_id, Some(100));
        assert!(inspected.ipv4.checksum_valid);
        match inspected.transport {
            TransportLayer::Tcp(tcp) => {
                assert_eq!(tcp.payload, b"GET /");
                // Offset = 18 (Eth+VLAN) + 20 (IPv4) + 20 (TCP) = 58
                assert_eq!(tcp.payload.as_ptr() as usize - frame.as_ptr() as usize, 58);
            }
            other => panic!("kỳ vọng TCP, nhận được {other:?}"),
        }
    }

    #[test]
    fn full_pipeline_supports_udp_and_rejects_non_ipv4_ethertype() {
        let mut udp = vec![0u8; 8];
        udp[0..2].copy_from_slice(&1024u16.to_be_bytes());
        udp[2..4].copy_from_slice(&53u16.to_be_bytes());
        udp[4..6].copy_from_slice(&12u16.to_be_bytes());
        udp.extend_from_slice(b"PING");
        let ip = make_ipv4_packet(5, 20 + 12, 17, &udp);
        let frame = wrap_ethernet(0x0800, None, &ip);

        let inspected = inspect_ethernet_ipv4(&frame).unwrap();
        assert!(matches!(
            inspected.transport,
            TransportLayer::Udp(ref u) if u.payload == b"PING"
        ));

        let arp_frame = wrap_ethernet(0x0806, None, &[0u8; 28]);
        assert!(matches!(
            inspect_ethernet_ipv4(&arp_frame),
            Err(ParseError::UnsupportedProtocol { code: 0x0806, .. })
        ));
    }

    #[test]
    fn checked_slice_and_integer_readers_prevent_overflow() {
        let buf = [0x12u8, 0x34, 0x56, 0x78];
        assert_eq!(read_u16_at(&buf, 0, Endian::Big, "test").unwrap(), 0x1234);
        assert_eq!(
            read_u16_at(&buf, 0, Endian::Little, "test").unwrap(),
            0x3412
        );
        assert_eq!(
            read_u32_at(&buf, 0, Endian::Big, "test").unwrap(),
            0x1234_5678
        );
        assert!(matches!(
            checked_slice(&buf, usize::MAX - 1, 4, "overflow"),
            Err(ParseError::ArithmeticOverflow { .. })
        ));
    }

    #[test]
    fn elf64_little_endian_parses_header_and_segments_zero_copy() {
        let elf_raw = build_demo_elf64();
        let elf = ElfFile::parse(&elf_raw).unwrap();
        assert_eq!(elf.header.class, ElfClass::Elf64);
        assert_eq!(elf.header.endian, Endian::Little);
        assert_eq!(elf.header.elf_type, ElfType::Executable);
        assert_eq!(elf.header.machine, TargetArch::X86_64);
        assert_eq!(elf.header.entry_point, 0x0040_1000);

        let phdrs: Vec<_> = elf.program_headers().collect();
        assert_eq!(phdrs.len(), 1);
        assert!(!phdrs[0].is_wx_violation());
        let seg = elf.segment_bytes(&phdrs[0]).unwrap();
        assert_eq!(&seg[..3], b"\x90\x90\xC3");
        assert_eq!(seg.as_ptr() as usize - elf_raw.as_ptr() as usize, 120);
    }

    #[test]
    fn elf32_little_endian_does_not_bleed_phoff_into_entry_point() {
        let mut v = make_elf_raw(1, 1, 52 + 32);
        v[16..18].copy_from_slice(&3u16.to_le_bytes()); // ET_DYN
        v[18..20].copy_from_slice(&0x03u16.to_le_bytes()); // x86
        v[24..28].copy_from_slice(&0x0804_8000u32.to_le_bytes()); // e_entry
        v[28..32].copy_from_slice(&52u32.to_le_bytes()); // e_phoff
        v[42..44].copy_from_slice(&32u16.to_le_bytes()); // e_phentsize
        v[44..46].copy_from_slice(&1u16.to_le_bytes()); // e_phnum

        let p = 52;
        v[p..p + 4].copy_from_slice(&1u32.to_le_bytes()); // PT_LOAD
        v[p + 24..p + 28].copy_from_slice(&7u32.to_le_bytes()); // R|W|X -> vi phạm W^X!

        let elf = ElfFile::parse(&v).unwrap();
        assert_eq!(elf.header.class, ElfClass::Elf32);
        assert_eq!(elf.header.elf_type, ElfType::SharedObject);
        assert_eq!(elf.header.machine, TargetArch::X86);
        assert_eq!(elf.header.entry_point, 0x0804_8000);
        let phdr = elf.program_headers().next().unwrap();
        assert!(phdr.is_wx_violation());
    }

    #[test]
    fn elf_big_endian_honours_ei_data_for_both_32_and_64() {
        let mut v64 = make_elf_raw(2, 2, 64);
        v64[18..20].copy_from_slice(&0x14u16.to_be_bytes()); // PowerPC
        v64[24..32].copy_from_slice(&0x1000_2000_3000_4000u64.to_be_bytes());
        let e64 = ElfFile::parse(&v64).unwrap();
        assert_eq!(e64.header.endian, Endian::Big);
        assert_eq!(e64.header.machine, TargetArch::PowerPc);
        assert_eq!(e64.header.entry_point, 0x1000_2000_3000_4000);

        let mut v32 = make_elf_raw(1, 2, 52);
        v32[18..20].copy_from_slice(&0x08u16.to_be_bytes()); // MIPS
        v32[24..28].copy_from_slice(&0x0040_0100u32.to_be_bytes());
        let e32 = ElfFile::parse(&v32).unwrap();
        assert_eq!(e32.header.machine, TargetArch::Mips);
        assert_eq!(e32.header.entry_point, 0x0040_0100);
    }

    #[test]
    fn elf_rejects_bad_magic_class_data_and_phdr_table_overflow() {
        assert!(matches!(
            ElfFile::parse(b"MZ0000000000000000"),
            Err(ParseError::InvalidMagic { .. })
        ));
        assert!(matches!(
            ElfFile::parse(&make_elf_raw(9, 1, 64)),
            Err(ParseError::InvalidField {
                field: "ELF.EI_CLASS",
                ..
            })
        ));
        assert!(matches!(
            ElfFile::parse(&make_elf_raw(2, 9, 64)),
            Err(ParseError::InvalidField {
                field: "ELF.EI_DATA",
                ..
            })
        ));

        let mut bad_phdr = make_elf_raw(2, 1, 64);
        bad_phdr[32..40].copy_from_slice(&(u64::MAX - 8).to_le_bytes()); // e_phoff gần MAX
        bad_phdr[54..56].copy_from_slice(&56u16.to_le_bytes());
        bad_phdr[56..58].copy_from_slice(&1u16.to_le_bytes());
        assert!(matches!(
            ElfFile::parse(&bad_phdr),
            Err(ParseError::ArithmeticOverflow { .. } | ParseError::UnexpectedEof { .. })
        ));
    }

    #[test]
    fn pe32_plus_parses_sections_and_maps_rva_to_file_offset() {
        let pe_raw = build_demo_pe32_plus();
        let pe = PeFile::parse(&pe_raw).unwrap();
        assert_eq!(pe.header.format, PeFormat::Pe32Plus);
        assert_eq!(pe.header.machine, TargetArch::X86_64);
        assert_eq!(pe.header.image_base, 0x0001_4000_0000);
        assert_eq!(pe.header.entry_point_rva, 0x1000);
        assert_eq!(pe.header.subsystem, Some(3));
        assert!(!pe.header.is_dll());

        let sections: Vec<_> = pe.sections().collect();
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].name_str(), ".text");
        assert!(!sections[0].is_wx_violation());
        assert_eq!(pe.rva_to_file_offset(0x1002), Some(242));
        assert_eq!(pe.rva_to_file_offset(0x9000), None);

        let sec_data = pe.section_bytes(&sections[0]).unwrap();
        assert_eq!(&sec_data[..4], &[0x48, 0x31, 0xC0, 0xC3]);
        assert_eq!(sec_data.as_ptr() as usize - pe_raw.as_ptr() as usize, 240);
    }

    #[test]
    fn pe32_parses_dll_and_detects_wx_packer_section() {
        let mut buf = vec![0u8; 256];
        buf[0..2].copy_from_slice(b"MZ");
        buf[0x3C..0x40].copy_from_slice(&0x40u32.to_le_bytes());
        let pe = 0x40;
        buf[pe..pe + 4].copy_from_slice(b"PE\0\0");
        let coff = pe + 4;
        buf[coff..coff + 2].copy_from_slice(&0x014Cu16.to_le_bytes()); // x86
        buf[coff + 2..coff + 4].copy_from_slice(&1u16.to_le_bytes());
        buf[coff + 16..coff + 18].copy_from_slice(&96u16.to_le_bytes());
        buf[coff + 18..coff + 20].copy_from_slice(&0x2002u16.to_le_bytes()); // DLL

        let opt = coff + 20;
        buf[opt..opt + 2].copy_from_slice(&0x010Bu16.to_le_bytes()); // PE32
        buf[opt + 16..opt + 20].copy_from_slice(&0x2000u32.to_le_bytes());
        buf[opt + 28..opt + 32].copy_from_slice(&0x1000_0000u32.to_le_bytes());

        let sec = opt + 96;
        buf[sec..sec + 8].copy_from_slice(b"UPX0\0\0\0\0");
        buf[sec + 8..sec + 12].copy_from_slice(&0x1000u32.to_le_bytes());
        buf[sec + 12..sec + 16].copy_from_slice(&0x1000u32.to_le_bytes());
        buf[sec + 36..sec + 40].copy_from_slice(&0xE000_0080u32.to_le_bytes()); // R | W | X

        let parsed = PeFile::parse(&buf).unwrap();
        assert_eq!(parsed.header.format, PeFormat::Pe32);
        assert_eq!(parsed.header.machine, TargetArch::X86);
        assert!(parsed.header.is_dll());
        assert_eq!(parsed.header.image_base, 0x1000_0000);
        let upx = parsed.sections().next().unwrap();
        assert_eq!(upx.name_str(), "UPX0");
        assert!(upx.is_wx_violation());
    }

    #[test]
    fn pe_rejects_malicious_e_lfanew_and_bad_signatures() {
        // e_lfanew trỏ ra ngoài cuối tệp (hoặc tràn cộng)
        let mut bad_lfanew = vec![0u8; 64];
        bad_lfanew[0..2].copy_from_slice(b"MZ");
        bad_lfanew[0x3C..0x40].copy_from_slice(&0xFFFF_FFF0u32.to_le_bytes());
        assert!(PeFile::parse(&bad_lfanew).is_err());

        // e_lfanew trỏ đè ngược vào DOS header (< 64)
        bad_lfanew[0x3C..0x40].copy_from_slice(&0x10u32.to_le_bytes());
        assert!(matches!(
            PeFile::parse(&bad_lfanew),
            Err(ParseError::InvalidField {
                field: "DOS.e_lfanew",
                ..
            })
        ));

        // Có MZ nhưng sai chữ ký "PE\0\0"
        let mut bad_sig = vec![0u8; 128];
        bad_sig[0..2].copy_from_slice(b"MZ");
        bad_sig[0x3C..0x40].copy_from_slice(&0x40u32.to_le_bytes());
        bad_sig[0x40..0x44].copy_from_slice(b"NE\0\0");
        assert!(matches!(
            PeFile::parse(&bad_sig),
            Err(ParseError::InvalidMagic {
                expected: "PE\\0\\0",
                ..
            })
        ));
    }

    #[test]
    fn detect_binary_kind_identifies_elf_pe_macho_and_disguised_files() {
        assert_eq!(detect_binary_kind(&build_demo_elf64()), BinaryKind::Elf);
        assert_eq!(detect_binary_kind(&build_demo_pe32_plus()), BinaryKind::Pe);
        assert_eq!(
            detect_binary_kind(&[0xCF, 0xFA, 0xED, 0xFE, 0, 0, 0, 0]),
            BinaryKind::MachO
        );
        // Hai byte 'MZ' thuần túy ở văn bản thường không có PE\0\0 hợp lệ -> Unknown
        assert_eq!(detect_binary_kind(b"MZ only text"), BinaryKind::Unknown);
    }

    #[test]
    fn summarize_inspection_produces_deterministic_report() {
        let net = build_demo_ethernet_ipv4_tcp();
        let elf = build_demo_elf64();
        let pe = build_demo_pe32_plus();
        let r1 = summarize_inspection(&net, &elf, &pe);
        let r2 = summarize_inspection(&net, &elf, &pe);
        assert_eq!(r1, r2);
        assert!(r1.contains("VLAN=Some(100)"));
        assert!(r1.contains("ChecksumOK=true"));
        assert!(r1.contains("Flags=ACK|PSH"));
        assert!(r1.contains("Entry=0x401000"));
        assert!(r1.contains("Sections=[\".text\"]"));
    }

    #[test]
    fn ipv4_decodes_fragment_flags_and_passes_icmp_as_raw() {
        let mut icmp_ip = make_ipv4_packet(5, 28, 1, b"ICMPDATA");
        // Flags = DF (0b010 = 2) -> top 3 bits = 0x40; fragment offset = 0x0123
        icmp_ip[6] = 0x41;
        icmp_ip[7] = 0x23;
        let csum_zero = [0u8; 2];
        icmp_ip[10..12].copy_from_slice(&csum_zero);
        let csum = compute_ipv4_checksum(&icmp_ip[..20]);
        icmp_ip[10..12].copy_from_slice(&csum.to_be_bytes());

        let frame = wrap_ethernet(0x0800, None, &icmp_ip);
        let inspected = inspect_ethernet_ipv4(&frame).unwrap();
        assert_eq!(inspected.ipv4.flags, 0b010);
        assert_eq!(inspected.ipv4.fragment_offset, 0x0123);
        assert!(inspected.ipv4.checksum_valid);
        assert_eq!(inspected.transport, TransportLayer::Raw(b"ICMPDATA"));
    }

    #[test]
    fn pe_section_name_handles_full_8_bytes_without_null_terminator() {
        let mut pe_raw = build_demo_pe32_plus();
        let sec = 0x40 + 4 + 20 + 112;
        pe_raw[sec..sec + 8].copy_from_slice(b".rdata12");
        let pe = PeFile::parse(&pe_raw).unwrap();
        let first = pe.sections().next().unwrap();
        assert_eq!(first.name_str(), ".rdata12");
    }

    #[test]
    fn parse_error_display_and_target_arch_labels_are_informative() {
        assert_eq!(
            TargetArch::from_elf_machine(0xB7).label(),
            "AArch64 (ARM64)"
        );
        assert_eq!(TargetArch::from_elf_machine(0xF3).label(), "RISC-V");
        assert_eq!(
            TargetArch::from_pe_machine(0xAA64).label(),
            "AArch64 (ARM64)"
        );
        assert_eq!(
            TargetArch::from_pe_machine(0x9999).label(),
            "Kiến trúc khác"
        );

        let err = ParseError::ArithmeticOverflow {
            context: "ELF PHDR",
        };
        assert!(err.to_string().contains("ELF PHDR"));
    }

    #[test]
    fn tcp_flags_formatting_covers_none_and_combinations() {
        assert_eq!(TcpFlags::from_byte(0).format_label(), "NONE");
        assert_eq!(
            TcpFlags::from_byte(0xFF).format_label(),
            "CWR|ECE|URG|ACK|PSH|RST|SYN|FIN"
        );
    }

    #[test]
    fn elf_segment_bytes_rejects_out_of_bounds_filesz() {
        let mut elf_raw = build_demo_elf64();
        // Sửa p_filesz của segment thành 9999 để kiểm tra bảo vệ đọc quá cuối tệp
        let p = 64;
        elf_raw[p + 32..p + 40].copy_from_slice(&9999u64.to_le_bytes());
        let elf = ElfFile::parse(&elf_raw).unwrap();
        let phdr = elf.program_headers().next().unwrap();
        assert!(matches!(
            elf.segment_bytes(&phdr),
            Err(ParseError::UnexpectedEof { .. })
        ));
    }

    #[test]
    fn pe_section_bytes_rejects_out_of_bounds_raw_pointer() {
        let mut pe_raw = build_demo_pe32_plus();
        let sec = 0x40 + 4 + 20 + 112;
        pe_raw[sec + 20..sec + 24].copy_from_slice(&5000u32.to_le_bytes());
        let pe = PeFile::parse(&pe_raw).unwrap();
        let first = pe.sections().next().unwrap();
        assert!(matches!(
            pe.section_bytes(&first),
            Err(ParseError::UnexpectedEof { .. })
        ));
    }

    #[test]
    fn elf_rejects_invalid_version_and_tiny_phentsize() {
        let mut bad_ver = make_elf_raw(2, 1, 64);
        bad_ver[6] = 2; // EI_VERSION != 1
        assert!(matches!(
            ElfFile::parse(&bad_ver),
            Err(ParseError::InvalidField {
                field: "ELF.EI_VERSION",
                ..
            })
        ));

        let mut bad_e_ver = make_elf_raw(2, 1, 64);
        bad_e_ver[20..24].copy_from_slice(&99u32.to_le_bytes());
        assert!(matches!(
            ElfFile::parse(&bad_e_ver),
            Err(ParseError::InvalidField {
                field: "ELF.e_version",
                ..
            })
        ));

        let mut bad_phent = make_elf_raw(2, 1, 128);
        bad_phent[32..40].copy_from_slice(&64u64.to_le_bytes());
        bad_phent[54..56].copy_from_slice(&12u16.to_le_bytes()); // < 56
        bad_phent[56..58].copy_from_slice(&1u16.to_le_bytes());
        assert!(matches!(
            ElfFile::parse(&bad_phent),
            Err(ParseError::InvalidField {
                field: "ELF.e_phentsize",
                ..
            })
        ));
    }

    #[test]
    fn pe_rejects_bad_optional_magic_and_truncated_optional_header() {
        let mut bad_opt_magic = build_demo_pe32_plus();
        let opt = 0x40 + 4 + 20;
        bad_opt_magic[opt..opt + 2].copy_from_slice(&0x9999u16.to_le_bytes());
        assert!(matches!(
            PeFile::parse(&bad_opt_magic),
            Err(ParseError::InvalidField {
                field: "OptionalHeader.Magic",
                ..
            })
        ));

        let mut short_opt = build_demo_pe32_plus();
        let coff = 0x40 + 4;
        short_opt[coff + 16..coff + 18].copy_from_slice(&16u16.to_le_bytes()); // quá ngắn cho ImageBase
        assert!(matches!(
            PeFile::parse(&short_opt),
            Err(ParseError::MalformedLength { .. })
        ));
    }
}
