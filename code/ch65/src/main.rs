#![forbid(unsafe_code)]
//! Chương 65 — Mạng máy tính & Giao thức: Từ Bit Trên Dây Tới HTTP.
//! Kiến trúc thuần `std` (Rust 2024), tất định ngoại tuyến, gồm 8 mô-đun cốt lõi:
//! `error`, `integrity`, `wire`, `tcp`, `congestion`, `routing`, `dns`, `http`, `sliding_window`.

pub mod error {
    use std::fmt;

    use crate::tcp::{TcpEvent, TcpState};
    use crate::wire::Layer;

    /// Lỗi chuẩn hóa cho toàn bộ ngăn xếp giao thức mô phỏng của Chương 65.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum NetError {
        TruncatedFrame {
            layer: Layer,
            expected_min: usize,
            actual: usize,
        },
        InvalidField {
            layer: Layer,
            field: &'static str,
            detail: String,
        },
        ChecksumMismatch {
            layer: Layer,
            computed: u16,
            expected: u16,
        },
        FcsMismatch {
            computed: u32,
            expected: u32,
        },
        InvalidTcpTransition {
            step: usize,
            state: TcpState,
            event: TcpEvent,
        },
        InvalidSubnet(String),
        DnsError(String),
        HttpParseError(String),
    }

    impl fmt::Display for NetError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::TruncatedFrame {
                    layer,
                    expected_min,
                    actual,
                } => write!(
                    f,
                    "[{layer}] khung tin bị cắt cụt: cần tối thiểu {expected_min} byte, nhận {actual} byte"
                ),
                Self::InvalidField {
                    layer,
                    field,
                    detail,
                } => write!(f, "[{layer}] trường `{field}` không hợp lệ: {detail}"),
                Self::ChecksumMismatch {
                    layer,
                    computed,
                    expected,
                } => write!(
                    f,
                    "[{layer}] sai tổng kiểm tra RFC 1071: tính 0x{computed:04X}, nhận 0x{expected:04X}"
                ),
                Self::FcsMismatch { computed, expected } => write!(
                    f,
                    "[L2 Liên kết] sai CRC-32 FCS: tính 0x{computed:08X}, nhận 0x{expected:08X}"
                ),
                Self::InvalidTcpTransition { step, state, event } => write!(
                    f,
                    "[L4 Giao vận] chuyển trạng thái bất hợp lệ tại bước {step}: ({state:?}, {event:?})"
                ),
                Self::InvalidSubnet(msg) => write!(f, "[L3 Mạng] lỗi CIDR: {msg}"),
                Self::DnsError(msg) => write!(f, "[L7 DNS] {msg}"),
                Self::HttpParseError(msg) => write!(f, "[L7 HTTP/1.1] {msg}"),
            }
        }
    }

    impl std::error::Error for NetError {}
}

pub mod integrity {
    /// Cộng bù-1 16-bit (RFC 1071) rồi lấy bù bit.
    /// Tính chất vàng: checksum của dữ liệu đã kèm checksum luôn bằng 0.
    pub fn checksum(data: &[u8]) -> u16 {
        let sum = ones_complement_acc(0, data);
        fold_ones_complement(sum)
    }

    /// Kiểm chứng gói tin đã kèm trường checksum 16-bit theo RFC 1071.
    pub fn verify_checksum(data_with_checksum: &[u8]) -> bool {
        checksum(data_with_checksum) == 0
    }

    /// Tổng kiểm tra TCP/UDP kèm Pseudo-Header IPv4 (RFC 9293):
    /// `src_ip(4) + dst_ip(4) + zero(1) + proto(1) + tcp_len(2) + tcp_segment`.
    pub fn tcp_pseudo_checksum(
        src_ip: [u8; 4],
        dst_ip: [u8; 4],
        protocol: u8,
        segment: &[u8],
    ) -> u16 {
        let mut pseudo = [0u8; 12];
        pseudo[0..4].copy_from_slice(&src_ip);
        pseudo[4..8].copy_from_slice(&dst_ip);
        pseudo[8] = 0;
        pseudo[9] = protocol;
        pseudo[10..12].copy_from_slice(&(segment.len() as u16).to_be_bytes());

        let acc = ones_complement_acc(0, &pseudo);
        let acc = ones_complement_acc(acc, segment);
        fold_ones_complement(acc)
    }

    /// Tính CRC-32 chuẩn IEEE 802.3 (đa thức phản chiếu `0xEDB88320`) dùng cho Ethernet FCS.
    /// Khác với RFC 1071, CRC-32 phát hiện được lỗi hoán vị từ 16-bit và mọi lỗi cụm bit <= 32 bit.
    pub fn crc32_ieee(data: &[u8]) -> u32 {
        let mut crc: u32 = 0xFFFF_FFFF;
        for &byte in data {
            crc ^= byte as u32;
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }

    fn ones_complement_acc(mut sum: u32, data: &[u8]) -> u32 {
        let mut i = 0;
        while i + 1 < data.len() {
            sum += u16::from_be_bytes([data[i], data[i + 1]]) as u32;
            i += 2;
        }
        if i < data.len() {
            sum += (data[i] as u32) << 8; // byte lẻ đệm 0 bên phải theo RFC 1071
        }
        sum
    }

    fn fold_ones_complement(mut sum: u32) -> u16 {
        while sum >> 16 != 0 {
            sum = (sum & 0xFFFF) + (sum >> 16);
        }
        !(sum as u16)
    }
}

pub mod wire {
    use std::fmt;

    use crate::error::NetError;
    use crate::integrity::{checksum, crc32_ieee, tcp_pseudo_checksum, verify_checksum};

    pub const ETHERTYPE_IPV4: u16 = 0x0800;
    pub const IP_PROTO_TCP: u8 = 6;
    pub const IP_PROTO_UDP: u8 = 17;

    /// Năm tầng thực dụng trong chồng giao thức Internet (OSI thu gọn).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub enum Layer {
        Physical = 1,
        DataLink = 2,
        Network = 3,
        Transport = 4,
        Application = 7,
    }

    impl fmt::Display for Layer {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let label = match self {
                Layer::Physical => "Vật lý",
                Layer::DataLink => "Liên kết",
                Layer::Network => "Mạng",
                Layer::Transport => "Giao vận",
                Layer::Application => "Ứng dụng",
            };
            write!(f, "L{} {label}", *self as u8)
        }
    }

    /// Gói tin đóng gói theo tầng: mỗi tầng bọc tải trọng tầng trên bằng phần đầu riêng.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Packet {
        pub layer: Layer,
        pub header: Vec<u8>,
        pub payload: Vec<u8>,
    }

    impl Packet {
        pub fn serialize(&self) -> Vec<u8> {
            let mut out = Vec::with_capacity(self.header.len() + self.payload.len());
            out.extend_from_slice(&self.header);
            out.extend_from_slice(&self.payload);
            out
        }

        /// Chuyển quyền sở hữu gói tầng trên và bọc vào phần đầu tầng dưới.
        pub fn wrap(self, lower: Layer, header: Vec<u8>) -> Packet {
            Packet {
                layer: lower,
                header,
                payload: self.serialize(),
            }
        }

        /// Tổng kích thước byte trên dây tại tầng này.
        pub fn size(&self) -> usize {
            self.header.len() + self.payload.len()
        }

        /// Tỉ lệ phần trăm chi phí bao bì cho `app_payload_len` byte dữ liệu thật.
        pub fn overhead_percent(&self, app_payload_len: usize) -> usize {
            let total = self.size();
            if total == 0 || app_payload_len > total {
                return 0;
            }
            (total - app_payload_len) * 100 / total
        }
    }

    /// Dựng chồng giao thức tối giản: HTTP (18B) + TCP (20B) + IPv4 (20B) + Ethernet (14B).
    pub fn encapsulate(app_data: &[u8]) -> Packet {
        let http = Packet {
            layer: Layer::Application,
            header: b"GET / HTTP/1.1\r\n\r\n".to_vec(),
            payload: app_data.to_vec(),
        };
        let tcp = http.wrap(Layer::Transport, vec![0u8; 20]);
        let ip = tcp.wrap(Layer::Network, vec![0u8; 20]);
        ip.wrap(Layer::DataLink, vec![0u8; 14])
    }

    /// Phần đầu IPv4 chuẩn RFC 791 (20 byte khi `ihl_words = 5`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Ipv4Header {
        pub ihl_words: u8,
        pub total_len: u16,
        pub ttl: u8,
        pub protocol: u8,
        pub checksum: u16,
        pub src: [u8; 4],
        pub dst: [u8; 4],
    }

    impl Ipv4Header {
        pub fn new(src: [u8; 4], dst: [u8; 4], ttl: u8, protocol: u8) -> Self {
            Self {
                ihl_words: 5,
                total_len: 20,
                ttl,
                protocol,
                checksum: 0,
                src,
                dst,
            }
        }

        pub fn encode(&self, payload: &[u8]) -> Result<Vec<u8>, NetError> {
            if self.ihl_words < 5 {
                return Err(NetError::InvalidField {
                    layer: Layer::Network,
                    field: "ihl",
                    detail: format!("IHL={} < 5 từ 32-bit", self.ihl_words),
                });
            }
            let header_len = (self.ihl_words as usize) * 4;
            let total =
                header_len
                    .checked_add(payload.len())
                    .ok_or_else(|| NetError::InvalidField {
                        layer: Layer::Network,
                        field: "total_len",
                        detail: "tràn độ dài gói IPv4".into(),
                    })?;
            let total_u16 = u16::try_from(total).map_err(|_| NetError::InvalidField {
                layer: Layer::Network,
                field: "total_len",
                detail: format!("{total} vượt quá 65535 byte"),
            })?;

            let mut buf = vec![0u8; total];
            buf[0] = (4 << 4) | (self.ihl_words & 0x0F);
            buf[2..4].copy_from_slice(&total_u16.to_be_bytes());
            buf[8] = self.ttl;
            buf[9] = self.protocol;
            buf[12..16].copy_from_slice(&self.src);
            buf[16..20].copy_from_slice(&self.dst);

            let hdr_cs = checksum(&buf[..header_len]);
            buf[10..12].copy_from_slice(&hdr_cs.to_be_bytes());
            buf[header_len..].copy_from_slice(payload);
            Ok(buf)
        }

        /// Giải mã không sao chép phần đầu IPv4 và cắt đúng `total_len` (loại bỏ đệm Ethernet).
        pub fn parse(bytes: &[u8]) -> Result<(Self, &[u8]), NetError> {
            if bytes.len() < 20 {
                return Err(NetError::TruncatedFrame {
                    layer: Layer::Network,
                    expected_min: 20,
                    actual: bytes.len(),
                });
            }
            let version = bytes[0] >> 4;
            if version != 4 {
                return Err(NetError::InvalidField {
                    layer: Layer::Network,
                    field: "version",
                    detail: format!("kỳ vọng IPv4 (4), nhận {version}"),
                });
            }
            let ihl_words = bytes[0] & 0x0F;
            let header_len = (ihl_words as usize) * 4;
            if ihl_words < 5 || header_len > bytes.len() {
                return Err(NetError::InvalidField {
                    layer: Layer::Network,
                    field: "ihl",
                    detail: format!(
                        "IHL={ihl_words} ({header_len}B) vượt khung {}B",
                        bytes.len()
                    ),
                });
            }
            let total_len = u16::from_be_bytes([bytes[2], bytes[3]]) as usize;
            if total_len < header_len || total_len > bytes.len() {
                return Err(NetError::InvalidField {
                    layer: Layer::Network,
                    field: "total_len",
                    detail: format!(
                        "total_len={total_len} ngoài khoảng [{header_len}, {}]",
                        bytes.len()
                    ),
                });
            }
            if !verify_checksum(&bytes[..header_len]) {
                let expected = u16::from_be_bytes([bytes[10], bytes[11]]);
                let mut hdr_zero = bytes[..header_len].to_vec();
                hdr_zero[10] = 0;
                hdr_zero[11] = 0;
                let computed = checksum(&hdr_zero);
                return Err(NetError::ChecksumMismatch {
                    layer: Layer::Network,
                    computed,
                    expected,
                });
            }

            let hdr = Ipv4Header {
                ihl_words,
                total_len: total_len as u16,
                ttl: bytes[8],
                protocol: bytes[9],
                checksum: u16::from_be_bytes([bytes[10], bytes[11]]),
                src: [bytes[12], bytes[13], bytes[14], bytes[15]],
                dst: [bytes[16], bytes[17], bytes[18], bytes[19]],
            };
            Ok((hdr, &bytes[header_len..total_len]))
        }
    }

    /// Các bit cờ điều khiển TCP chuẩn RFC 9293.
    pub struct TcpFlags;
    impl TcpFlags {
        pub const FIN: u8 = 0x01;
        pub const SYN: u8 = 0x02;
        pub const RST: u8 = 0x04;
        pub const PSH: u8 = 0x08;
        pub const ACK: u8 = 0x10;
    }

    /// Phần đầu TCP tối thiểu 20 byte kèm tổng kiểm tra pseudo-header.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct TcpHeader {
        pub src_port: u16,
        pub dst_port: u16,
        pub seq: u32,
        pub ack: u32,
        pub data_offset_words: u8,
        pub flags: u8,
        pub window: u16,
        pub checksum: u16,
    }

    impl TcpHeader {
        pub fn new(
            src_port: u16,
            dst_port: u16,
            seq: u32,
            ack: u32,
            flags: u8,
            window: u16,
        ) -> Self {
            Self {
                src_port,
                dst_port,
                seq,
                ack,
                data_offset_words: 5,
                flags,
                window,
                checksum: 0,
            }
        }

        pub fn encode(
            &self,
            src_ip: [u8; 4],
            dst_ip: [u8; 4],
            payload: &[u8],
        ) -> Result<Vec<u8>, NetError> {
            if self.data_offset_words < 5 {
                return Err(NetError::InvalidField {
                    layer: Layer::Transport,
                    field: "data_offset",
                    detail: format!("data_offset={} < 5", self.data_offset_words),
                });
            }
            let header_len = (self.data_offset_words as usize) * 4;
            let total =
                header_len
                    .checked_add(payload.len())
                    .ok_or_else(|| NetError::InvalidField {
                        layer: Layer::Transport,
                        field: "payload",
                        detail: "tràn kích thước phân đoạn TCP".into(),
                    })?;
            let mut seg = vec![0u8; total];
            seg[0..2].copy_from_slice(&self.src_port.to_be_bytes());
            seg[2..4].copy_from_slice(&self.dst_port.to_be_bytes());
            seg[4..8].copy_from_slice(&self.seq.to_be_bytes());
            seg[8..12].copy_from_slice(&self.ack.to_be_bytes());
            seg[12] = (self.data_offset_words & 0x0F) << 4;
            seg[13] = self.flags;
            seg[14..16].copy_from_slice(&self.window.to_be_bytes());
            seg[header_len..].copy_from_slice(payload);

            let cs = tcp_pseudo_checksum(src_ip, dst_ip, IP_PROTO_TCP, &seg);
            seg[16..18].copy_from_slice(&cs.to_be_bytes());
            Ok(seg)
        }

        pub fn parse(
            src_ip: [u8; 4],
            dst_ip: [u8; 4],
            bytes: &[u8],
        ) -> Result<(Self, &[u8]), NetError> {
            if bytes.len() < 20 {
                return Err(NetError::TruncatedFrame {
                    layer: Layer::Transport,
                    expected_min: 20,
                    actual: bytes.len(),
                });
            }
            let data_offset_words = bytes[12] >> 4;
            let header_len = (data_offset_words as usize) * 4;
            if data_offset_words < 5 || header_len > bytes.len() {
                return Err(NetError::InvalidField {
                    layer: Layer::Transport,
                    field: "data_offset",
                    detail: format!(
                        "data_offset={data_offset_words} ({header_len}B) vượt đoạn {}B",
                        bytes.len()
                    ),
                });
            }
            if tcp_pseudo_checksum(src_ip, dst_ip, IP_PROTO_TCP, bytes) != 0 {
                let expected = u16::from_be_bytes([bytes[16], bytes[17]]);
                let mut zero_cs = bytes.to_vec();
                zero_cs[16] = 0;
                zero_cs[17] = 0;
                let computed = tcp_pseudo_checksum(src_ip, dst_ip, IP_PROTO_TCP, &zero_cs);
                return Err(NetError::ChecksumMismatch {
                    layer: Layer::Transport,
                    computed,
                    expected,
                });
            }

            let hdr = TcpHeader {
                src_port: u16::from_be_bytes([bytes[0], bytes[1]]),
                dst_port: u16::from_be_bytes([bytes[2], bytes[3]]),
                seq: u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
                ack: u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
                data_offset_words,
                flags: bytes[13],
                window: u16::from_be_bytes([bytes[14], bytes[15]]),
                checksum: u16::from_be_bytes([bytes[16], bytes[17]]),
            };
            Ok((hdr, &bytes[header_len..]))
        }
    }

    /// Khung Ethernet II tối thiểu 64 byte trên dây (14B đầu + >= 46B tải trọng + 4B CRC-32 FCS).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct EthernetFrame<'a> {
        pub dst_mac: [u8; 6],
        pub src_mac: [u8; 6],
        pub ethertype: u16,
        pub payload: &'a [u8],
        pub fcs: u32,
    }

    impl<'a> EthernetFrame<'a> {
        pub fn encode_with_fcs(
            dst_mac: [u8; 6],
            src_mac: [u8; 6],
            ethertype: u16,
            payload: &[u8],
        ) -> Vec<u8> {
            let padded_len = payload.len().max(46);
            let mut frame = Vec::with_capacity(14 + padded_len + 4);
            frame.extend_from_slice(&dst_mac);
            frame.extend_from_slice(&src_mac);
            frame.extend_from_slice(&ethertype.to_be_bytes());
            frame.extend_from_slice(payload);
            frame.resize(14 + padded_len, 0);
            let fcs = crc32_ieee(&frame);
            frame.extend_from_slice(&fcs.to_le_bytes());
            frame
        }

        pub fn parse_with_fcs(frame: &'a [u8]) -> Result<Self, NetError> {
            if frame.len() < 18 {
                return Err(NetError::TruncatedFrame {
                    layer: Layer::DataLink,
                    expected_min: 18,
                    actual: frame.len(),
                });
            }
            let fcs_offset = frame.len() - 4;
            let expected = u32::from_le_bytes([
                frame[fcs_offset],
                frame[fcs_offset + 1],
                frame[fcs_offset + 2],
                frame[fcs_offset + 3],
            ]);
            let computed = crc32_ieee(&frame[..fcs_offset]);
            if computed != expected {
                return Err(NetError::FcsMismatch { computed, expected });
            }

            let mut dst_mac = [0u8; 6];
            let mut src_mac = [0u8; 6];
            dst_mac.copy_from_slice(&frame[0..6]);
            src_mac.copy_from_slice(&frame[6..12]);
            let ethertype = u16::from_be_bytes([frame[12], frame[13]]);
            Ok(Self {
                dst_mac,
                src_mac,
                ethertype,
                payload: &frame[14..fcs_offset],
                fcs: expected,
            })
        }
    }

    /// Góc nhìn không sao chép sau khi bóc tách đầy đủ khung dây L2 -> L3 -> L4 -> L7.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DecapsulatedWire<'a> {
        pub eth: EthernetFrame<'a>,
        pub ip: Ipv4Header,
        pub tcp: TcpHeader,
        pub app_payload: &'a [u8],
    }

    /// Đóng gói đầy đủ L7 -> TCP -> IPv4 -> Ethernet II kèm FCS và tổng kiểm tra thật.
    pub fn encapsulate_wire(
        src_mac: [u8; 6],
        dst_mac: [u8; 6],
        ip: Ipv4Header,
        tcp: TcpHeader,
        app_payload: &[u8],
    ) -> Result<Vec<u8>, NetError> {
        let tcp_bytes = tcp.encode(ip.src, ip.dst, app_payload)?;
        let ip_bytes = ip.encode(&tcp_bytes)?;
        Ok(EthernetFrame::encode_with_fcs(
            dst_mac,
            src_mac,
            ETHERTYPE_IPV4,
            &ip_bytes,
        ))
    }

    /// Bóc tách không sao chép toàn chuỗi L2 -> L3 -> L4 -> L7, xác minh mọi tổng kiểm tra.
    pub fn decapsulate_wire(frame: &[u8]) -> Result<DecapsulatedWire<'_>, NetError> {
        let eth = EthernetFrame::parse_with_fcs(frame)?;
        if eth.ethertype != ETHERTYPE_IPV4 {
            return Err(NetError::InvalidField {
                layer: Layer::DataLink,
                field: "ethertype",
                detail: format!("chỉ hỗ trợ IPv4 (0x0800), nhận 0x{:04X}", eth.ethertype),
            });
        }
        let (ip, ip_payload) = Ipv4Header::parse(eth.payload)?;
        if ip.protocol != IP_PROTO_TCP {
            return Err(NetError::InvalidField {
                layer: Layer::Network,
                field: "protocol",
                detail: format!("kỳ vọng TCP (6), nhận {}", ip.protocol),
            });
        }
        let (tcp, app_payload) = TcpHeader::parse(ip.src, ip.dst, ip_payload)?;
        Ok(DecapsulatedWire {
            eth,
            ip,
            tcp,
            app_payload,
        })
    }
}

pub mod tcp {
    use crate::error::NetError;

    /// 11 trạng thái chuẩn của máy trạng thái hữu hạn TCP (RFC 793 / RFC 9293).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TcpState {
        Closed,
        Listen,
        SynSent,
        SynReceived,
        Established,
        FinWait1,
        FinWait2,
        Closing,
        TimeWait,
        CloseWait,
        LastAck,
    }

    /// Các sự kiện đầu vào tác động lên máy trạng thái TCP.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TcpEvent {
        ActiveOpen,
        PassiveOpen,
        RecvSyn,
        RecvSynAck,
        RecvAck,
        RecvFin,
        AppClose,
        Timeout,
    }

    /// Chuyển trạng thái TCP theo RFC 9293. Trả về `None` nếu sự kiện không hợp lệ.
    pub fn transition(state: TcpState, event: TcpEvent) -> Option<TcpState> {
        use TcpEvent::*;
        use TcpState::*;
        Some(match (state, event) {
            (Closed, ActiveOpen) => SynSent,
            (Closed, PassiveOpen) => Listen,
            (Listen, RecvSyn) => SynReceived,
            (SynSent, RecvSynAck) => Established,
            (SynSent, RecvSyn) => SynReceived, // mở đồng thời (simultaneous open)
            (SynReceived, RecvAck) => Established,

            (Established, AppClose) => FinWait1,
            (FinWait1, RecvAck) => FinWait2,
            (FinWait2, RecvFin) => TimeWait,
            (FinWait1, RecvFin) => Closing, // đóng đồng thời
            (Closing, RecvAck) => TimeWait,
            (TimeWait, Timeout) => Closed,

            (Established, RecvFin) => CloseWait,
            (CloseWait, AppClose) => LastAck,
            (LastAck, RecvAck) => Closed,
            _ => return None,
        })
    }

    /// Chạy một chuỗi sự kiện; trả về trạng thái cuối hoặc `(chỉ_số, trạng_thái, sự_kiện)`.
    pub fn run_session(
        mut state: TcpState,
        events: &[TcpEvent],
    ) -> Result<TcpState, (usize, TcpState, TcpEvent)> {
        for (i, &event) in events.iter().enumerate() {
            state = transition(state, event).ok_or((i, state, event))?;
        }
        Ok(state)
    }

    /// Ghi lại đầy đủ dấu vết từng bước chuyển trạng thái dưới dạng `Result<_, NetError>`.
    pub fn trace_session(
        mut state: TcpState,
        events: &[TcpEvent],
    ) -> Result<Vec<(TcpState, TcpEvent, TcpState)>, NetError> {
        let mut trace = Vec::with_capacity(events.len());
        for (step, &event) in events.iter().enumerate() {
            let next = transition(state, event).ok_or(NetError::InvalidTcpTransition {
                step,
                state,
                event,
            })?;
            trace.push((state, event, next));
            state = next;
        }
        Ok(trace)
    }

    /// Mô phỏng tổng thời gian kẹt do tương tác giữa thuật toán Nagle và Delayed ACK.
    /// Khi gửi liên tiếp nhiều mảnh nhỏ hơn `mss` và bật cả hai cơ chế, mỗi cặp gửi nhỏ
    /// bị giữ lại chờ bộ đếm `ack_delay_ms` của đầu nhận hết hạn.
    pub fn nagle_delayed_ack_stall_ms(
        nagle_enabled: bool,
        delayed_ack_enabled: bool,
        write_sizes: &[usize],
        mss: usize,
        ack_delay_ms: u64,
    ) -> u64 {
        if !nagle_enabled || !delayed_ack_enabled || mss == 0 {
            return 0;
        }
        let mut stall_ms = 0u64;
        let mut unacked_small = false;

        for &size in write_sizes {
            if size == 0 {
                continue;
            }
            if size >= mss {
                unacked_small = false;
            } else {
                if unacked_small {
                    // Nagle chặn mảnh nhỏ kế tiếp cho tới khi Delayed ACK trả về.
                    stall_ms += ack_delay_ms;
                }
                unacked_small = true;
            }
        }
        stall_ms
    }
}

pub mod congestion {
    /// Hai pha cơ bản của điều khiển tắc nghẽn TCP Reno.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum CongestionPhase {
        SlowStart,
        CongestionAvoidance,
    }

    /// Mô phỏng cửa sổ tắc nghẽn `cwnd` (đơn vị MSS) và ngưỡng `ssthresh`.
    #[derive(Debug, Clone)]
    pub struct CongestionControl {
        pub cwnd: f64,
        pub ssthresh: f64,
        pub phase: CongestionPhase,
        pub history: Vec<f64>,
    }

    impl CongestionControl {
        pub fn new(initial_ssthresh: f64) -> Self {
            Self {
                cwnd: 1.0,
                ssthresh: initial_ssthresh,
                phase: CongestionPhase::SlowStart,
                history: vec![1.0],
            }
        }

        pub fn on_ack(&mut self) {
            match self.phase {
                CongestionPhase::SlowStart => {
                    self.cwnd *= 2.0;
                    if self.cwnd >= self.ssthresh {
                        self.cwnd = self.ssthresh;
                        self.phase = CongestionPhase::CongestionAvoidance;
                    }
                }
                CongestionPhase::CongestionAvoidance => {
                    self.cwnd += 1.0;
                }
            }
            self.history.push(self.cwnd);
        }

        pub fn on_triple_dup_ack(&mut self) {
            self.ssthresh = (self.cwnd / 2.0).max(2.0);
            self.cwnd = self.ssthresh;
            self.phase = CongestionPhase::CongestionAvoidance;
            self.history.push(self.cwnd);
        }

        pub fn on_timeout(&mut self) {
            self.ssthresh = (self.cwnd / 2.0).max(2.0);
            self.cwnd = 1.0;
            self.phase = CongestionPhase::SlowStart;
            self.history.push(self.cwnd);
        }
    }

    /// Mô phỏng hai luồng chia sẻ đường truyền dung lượng `capacity`:
    /// - `mul_inc = None`: AIMD (tăng +1, giảm ×0.5) -> hội tụ về công bằng `a == b`.
    /// - `mul_inc = Some(k)`: MIMD (tăng ×k, giảm ×0.5) -> tỉ lệ lệch ban đầu giữ nguyên mãi.
    pub fn simulate_aimd_vs_mimd(
        mut flow_a: f64,
        mut flow_b: f64,
        capacity: f64,
        rounds: usize,
        mul_inc: Option<f64>,
    ) -> Vec<(f64, f64)> {
        let mut trace = Vec::with_capacity(rounds + 1);
        trace.push((flow_a, flow_b));
        for _ in 0..rounds {
            if flow_a + flow_b <= capacity {
                match mul_inc {
                    None => {
                        flow_a += 1.0;
                        flow_b += 1.0;
                    }
                    Some(k) => {
                        flow_a *= k;
                        flow_b *= k;
                    }
                }
            } else {
                flow_a *= 0.5;
                flow_b *= 0.5;
            }
            trace.push((flow_a, flow_b));
        }
        trace
    }

    /// Chỉ số công bằng Jain: `(sum x_i)^2 / (n * sum x_i^2)` thuộc `[1/n, 1.0]`.
    pub fn jain_fairness_index(rates: &[f64]) -> f64 {
        if rates.is_empty() {
            return 1.0;
        }
        let sum: f64 = rates.iter().sum();
        let sum_sq: f64 = rates.iter().map(|x| x * x).sum();
        if sum_sq == 0.0 {
            return 1.0;
        }
        (sum * sum) / ((rates.len() as f64) * sum_sq)
    }
}

pub mod routing {
    use crate::error::NetError;

    /// Khối địa chỉ CIDR `IPv4/prefix`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Subnet {
        pub address: u32,
        pub prefix: u8,
    }

    impl Subnet {
        pub fn try_parse(s: &str) -> Result<Subnet, NetError> {
            let (ip, len) = s
                .split_once('/')
                .ok_or_else(|| NetError::InvalidSubnet(format!("thiếu dấu '/' trong '{s}'")))?;
            let mut octets = [0u8; 4];
            let mut count = 0usize;
            for part in ip.split('.') {
                if count >= 4 {
                    return Err(NetError::InvalidSubnet(format!("quá 4 octet trong '{s}'")));
                }
                octets[count] = part.parse::<u8>().map_err(|_| {
                    NetError::InvalidSubnet(format!("octet không hợp lệ '{part}' trong '{s}'"))
                })?;
                count += 1;
            }
            if count != 4 {
                return Err(NetError::InvalidSubnet(format!("thiếu octet trong '{s}'")));
            }
            let prefix: u8 = len.parse().map_err(|_| {
                NetError::InvalidSubnet(format!("độ dài tiền tố không hợp lệ '{len}'"))
            })?;
            if prefix > 32 {
                return Err(NetError::InvalidSubnet(format!(
                    "tiền tố /{prefix} vượt quá 32 bit IPv4"
                )));
            }
            Ok(Subnet {
                address: u32::from_be_bytes(octets),
                prefix,
            })
        }

        pub fn parse(s: &str) -> Option<Subnet> {
            Self::try_parse(s).ok()
        }

        pub fn mask(&self) -> u32 {
            if self.prefix == 0 {
                0
            } else {
                !0u32 << (32 - self.prefix)
            }
        }

        pub fn network_address(&self) -> u32 {
            self.address & self.mask()
        }

        pub fn broadcast(&self) -> u32 {
            self.network_address() | !self.mask()
        }

        pub fn usable_hosts(&self) -> u64 {
            match self.prefix {
                32 => 1,
                31 => 2, // RFC 3021: liên kết điểm-điểm
                p => (1u64 << (32 - p)) - 2,
            }
        }

        pub fn first_host(&self) -> Option<u32> {
            match self.prefix {
                32 | 31 => Some(self.network_address()),
                _ => Some(self.network_address() + 1),
            }
        }

        pub fn last_host(&self) -> Option<u32> {
            match self.prefix {
                32 => Some(self.network_address()),
                31 => Some(self.broadcast()),
                _ => Some(self.broadcast() - 1),
            }
        }

        pub fn is_canonical(&self) -> bool {
            self.address == self.network_address()
        }

        pub fn contains(&self, ip: u32) -> bool {
            (ip & self.mask()) == self.network_address()
        }

        pub fn display(ip: u32) -> String {
            let b = ip.to_be_bytes();
            format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3])
        }
    }

    /// Định tuyến khớp tiền tố dài nhất (Longest Prefix Match).
    pub fn match_route<'a>(table: &'a [(Subnet, &'a str)], ip: u32) -> Option<&'a str> {
        table
            .iter()
            .filter(|(subnet, _)| subnet.contains(ip))
            .max_by_key(|(subnet, _)| subnet.prefix)
            .map(|(_, iface)| *iface)
    }

    /// Mục định tuyến mở rộng có trọng số (metric) để phá hòa khi tiền tố bằng nhau.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct RouteEntry<'a> {
        pub prefix: Subnet,
        pub iface: &'a str,
        pub metric: u16,
    }

    /// Khớp tiền tố dài nhất trước; nếu cùng độ dài tiền tố thì chọn `metric` nhỏ nhất.
    pub fn match_route_with_metric<'a>(
        table: &'a [RouteEntry<'a>],
        ip: u32,
    ) -> Option<&'a RouteEntry<'a>> {
        table
            .iter()
            .filter(|entry| entry.prefix.contains(ip))
            .max_by(|a, b| {
                a.prefix
                    .prefix
                    .cmp(&b.prefix.prefix)
                    .then_with(|| b.metric.cmp(&a.metric))
            })
    }
}

pub mod dns {
    use std::collections::HashSet;

    use crate::error::NetError;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum DnsRecord {
        A(String),
        AAAA(String),
        CNAME(String),
        NS(String),
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DnsResolution {
        pub ip: String,
        pub hops: Vec<String>,
    }

    pub struct DnsServer {
        pub records: Vec<(String, DnsRecord)>,
    }

    impl DnsServer {
        pub fn normalize_name(name: &str) -> String {
            name.trim().trim_end_matches('.').to_ascii_lowercase()
        }

        /// Phân giải tên miền, đi theo CNAME và chặn vòng lặp tối đa 8 bước.
        pub fn resolve(&self, name: &str) -> Result<String, String> {
            self.resolve_trace(name).map(|r| r.ip).map_err(|e| match e {
                NetError::DnsError(msg) => msg,
                other => other.to_string(),
            })
        }

        /// Phân giải đầy đủ kèm dấu vết chuỗi CNAME và phát hiện vòng lặp tức thì.
        pub fn resolve_trace(&self, name: &str) -> Result<DnsResolution, NetError> {
            let mut current = Self::normalize_name(name);
            if current.is_empty() {
                return Err(NetError::DnsError("tên miền rỗng".into()));
            }
            let mut hops = Vec::new();
            let mut visited = HashSet::new();

            for _ in 0..8 {
                if !visited.insert(current.clone()) {
                    return Err(NetError::DnsError(format!(
                        "phát hiện vòng lặp CNAME tại {current}"
                    )));
                }
                hops.push(current.clone());
                let found = self
                    .records
                    .iter()
                    .find(|(rec_name, _)| Self::normalize_name(rec_name) == current);
                match found {
                    Some((_, DnsRecord::A(ip))) => {
                        return Ok(DnsResolution {
                            ip: ip.clone(),
                            hops,
                        });
                    }
                    Some((_, DnsRecord::AAAA(ip6))) => {
                        return Ok(DnsResolution {
                            ip: ip6.clone(),
                            hops,
                        });
                    }
                    Some((_, DnsRecord::CNAME(target))) => {
                        current = Self::normalize_name(target);
                    }
                    Some((_, DnsRecord::NS(ns))) => {
                        return Err(NetError::DnsError(format!(
                            "cần hỏi máy chủ tên miền ủy quyền {ns} cho {current}"
                        )));
                    }
                    None => {
                        return Err(NetError::DnsError(format!(
                            "NXDOMAIN: không có bản ghi cho {current}"
                        )));
                    }
                }
            }
            Err(NetError::DnsError(
                "vượt quá 8 bước CNAME — nghi ngờ vòng lặp".into(),
            ))
        }
    }
}

pub mod http {
    use crate::error::NetError;
    use crate::wire::Layer;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum HttpMethod {
        Get,
        Post,
        Head,
    }

    impl HttpMethod {
        pub fn as_str(self) -> &'static str {
            match self {
                Self::Get => "GET",
                Self::Post => "POST",
                Self::Head => "HEAD",
            }
        }

        pub fn parse(s: &str) -> Result<Self, NetError> {
            match s {
                "GET" => Ok(Self::Get),
                "POST" => Ok(Self::Post),
                "HEAD" => Ok(Self::Head),
                other => Err(NetError::HttpParseError(format!(
                    "phương thức không hỗ trợ: {other}"
                ))),
            }
        }
    }

    /// Khung yêu cầu HTTP/1.1 chuẩn RFC 9112 (bắt buộc `Host`, hỗ trợ `Content-Length`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct HttpRequest {
        pub method: HttpMethod,
        pub path: String,
        pub host: String,
        pub headers: Vec<(String, String)>,
        pub body: Vec<u8>,
    }

    impl HttpRequest {
        pub fn new_get(host: &str, path: &str) -> Self {
            Self {
                method: HttpMethod::Get,
                path: path.to_string(),
                host: host.to_string(),
                headers: vec![("Connection".into(), "keep-alive".into())],
                body: Vec::new(),
            }
        }

        pub fn encode(&self) -> Vec<u8> {
            let mut out = format!(
                "{} {} HTTP/1.1\r\nHost: {}\r\n",
                self.method.as_str(),
                self.path,
                self.host
            );
            let has_cl = self
                .headers
                .iter()
                .any(|(k, _)| k.eq_ignore_ascii_case("content-length"));
            if !self.body.is_empty() && !has_cl {
                out.push_str(&format!("Content-Length: {}\r\n", self.body.len()));
            }
            for (k, v) in &self.headers {
                out.push_str(&format!("{k}: {v}\r\n"));
            }
            out.push_str("\r\n");
            let mut bytes = out.into_bytes();
            bytes.extend_from_slice(&self.body);
            bytes
        }

        /// Phân tích yêu cầu HTTP/1.1 từ luồng byte TCP; trả về `(HttpRequest, số_byte_tiêu_thụ)`.
        pub fn parse(raw: &[u8]) -> Result<(Self, usize), NetError> {
            let hdr_end = find_header_end(raw).ok_or(NetError::TruncatedFrame {
                layer: Layer::Application,
                expected_min: raw.len() + 4,
                actual: raw.len(),
            })?;
            let header_text = std::str::from_utf8(&raw[..hdr_end])
                .map_err(|_| NetError::HttpParseError("header không phải UTF-8/ASCII".into()))?;
            let mut lines = header_text.split("\r\n");
            let start_line = lines
                .next()
                .ok_or_else(|| NetError::HttpParseError("thiếu dòng yêu cầu".into()))?;
            let mut parts = start_line.split(' ');
            let method = HttpMethod::parse(
                parts
                    .next()
                    .ok_or_else(|| NetError::HttpParseError("thiếu method".into()))?,
            )?;
            let path = parts
                .next()
                .ok_or_else(|| NetError::HttpParseError("thiếu đường dẫn".into()))?
                .to_string();
            let version = parts
                .next()
                .ok_or_else(|| NetError::HttpParseError("thiếu phiên bản HTTP".into()))?;
            if version != "HTTP/1.1" || parts.next().is_some() {
                return Err(NetError::HttpParseError(format!(
                    "phiên bản hoặc dòng đầu sai: {start_line}"
                )));
            }

            let parsed_hdrs = parse_headers(lines, true)?;
            let body_start = hdr_end + 4;
            let total_len = body_start + parsed_hdrs.content_len;
            if raw.len() < total_len {
                return Err(NetError::TruncatedFrame {
                    layer: Layer::Application,
                    expected_min: total_len,
                    actual: raw.len(),
                });
            }
            let host = parsed_hdrs.host.ok_or_else(|| {
                NetError::HttpParseError(
                    "HTTP/1.1 bắt buộc có header Host (400 Bad Request)".into(),
                )
            })?;
            Ok((
                Self {
                    method,
                    path,
                    host,
                    headers: parsed_hdrs.headers,
                    body: raw[body_start..total_len].to_vec(),
                },
                total_len,
            ))
        }
    }

    /// Khung phản hồi HTTP/1.1 chuẩn RFC 9112.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct HttpResponse {
        pub status_code: u16,
        pub reason: String,
        pub headers: Vec<(String, String)>,
        pub body: Vec<u8>,
    }

    impl HttpResponse {
        pub fn encode(&self) -> Vec<u8> {
            let mut out = format!("HTTP/1.1 {} {}\r\n", self.status_code, self.reason);
            let has_cl = self
                .headers
                .iter()
                .any(|(k, _)| k.eq_ignore_ascii_case("content-length"));
            if !has_cl {
                out.push_str(&format!("Content-Length: {}\r\n", self.body.len()));
            }
            for (k, v) in &self.headers {
                out.push_str(&format!("{k}: {v}\r\n"));
            }
            out.push_str("\r\n");
            let mut bytes = out.into_bytes();
            bytes.extend_from_slice(&self.body);
            bytes
        }

        pub fn parse(raw: &[u8]) -> Result<(Self, usize), NetError> {
            let hdr_end = find_header_end(raw).ok_or(NetError::TruncatedFrame {
                layer: Layer::Application,
                expected_min: raw.len() + 4,
                actual: raw.len(),
            })?;
            let header_text = std::str::from_utf8(&raw[..hdr_end])
                .map_err(|_| NetError::HttpParseError("header phản hồi không hợp lệ".into()))?;
            let mut lines = header_text.split("\r\n");
            let status_line = lines
                .next()
                .ok_or_else(|| NetError::HttpParseError("thiếu dòng trạng thái".into()))?;
            let (ver, rest) = status_line
                .split_once(' ')
                .ok_or_else(|| NetError::HttpParseError("sai cú pháp dòng trạng thái".into()))?;
            if ver != "HTTP/1.1" {
                return Err(NetError::HttpParseError(format!(
                    "không phải HTTP/1.1: {ver}"
                )));
            }
            let (code_str, reason) = rest.split_once(' ').unwrap_or((rest, ""));
            let status_code: u16 = code_str.parse().map_err(|_| {
                NetError::HttpParseError(format!("mã trạng thái không hợp lệ: {code_str}"))
            })?;

            let parsed_hdrs = parse_headers(lines, false)?;
            let body_start = hdr_end + 4;
            let total_len = body_start + parsed_hdrs.content_len;
            if raw.len() < total_len {
                return Err(NetError::TruncatedFrame {
                    layer: Layer::Application,
                    expected_min: total_len,
                    actual: raw.len(),
                });
            }
            Ok((
                Self {
                    status_code,
                    reason: reason.to_string(),
                    headers: parsed_hdrs.headers,
                    body: raw[body_start..total_len].to_vec(),
                },
                total_len,
            ))
        }
    }

    /// Ước lượng tổng số RTT cho trang web gồm `num_objects` tài nguyên (1 DNS + TCP + TLS 1.3 + HTTP).
    pub fn estimate_http_page_rtts(
        num_objects: usize,
        keep_alive: bool,
        use_tls_13: bool,
    ) -> usize {
        if num_objects == 0 {
            return 0;
        }
        let tls_rtts = usize::from(use_tls_13);
        let first_object = 1 + 1 + tls_rtts + 1; // DNS + TCP SYN/ACK + TLS1.3 + GET
        if keep_alive {
            first_object + (num_objects - 1)
        } else {
            let per_new_conn = 1 + tls_rtts + 1; // TCP + TLS + GET
            first_object + (num_objects - 1) * per_new_conn
        }
    }

    fn find_header_end(raw: &[u8]) -> Option<usize> {
        raw.windows(4).position(|w| w == b"\r\n\r\n")
    }

    struct ParsedHeaders {
        headers: Vec<(String, String)>,
        host: Option<String>,
        content_len: usize,
    }

    fn parse_headers<'a>(
        lines: impl Iterator<Item = &'a str>,
        track_host: bool,
    ) -> Result<ParsedHeaders, NetError> {
        let mut headers = Vec::new();
        let mut host = None;
        let mut content_len = 0usize;
        for line in lines {
            if line.is_empty() {
                continue;
            }
            let (k, v) = line
                .split_once(':')
                .ok_or_else(|| NetError::HttpParseError(format!("header thiếu dấu ':': {line}")))?;
            let val = v.trim();
            if track_host && k.eq_ignore_ascii_case("host") {
                if val.is_empty() {
                    return Err(NetError::HttpParseError("header Host rỗng".into()));
                }
                host = Some(val.to_string());
            } else if k.eq_ignore_ascii_case("content-length") {
                content_len = val
                    .parse::<usize>()
                    .map_err(|_| NetError::HttpParseError(format!("Content-Length sai: {val}")))?;
            } else {
                headers.push((k.trim().to_string(), val.to_string()));
            }
        }
        Ok(ParsedHeaders {
            headers,
            host,
            content_len,
        })
    }
}

pub mod sliding_window {
    use std::collections::VecDeque;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TransferResult {
        pub delivered: Vec<u32>,
        pub send_count: usize,
    }

    /// Go-Back-N theo lượt: gặp 1 gói mất trong cửa sổ thì bỏ mọi gói sau nó ở lượt đó
    /// và gửi lại toàn bộ từ gói mất trở đi. Trả rỗng an toàn nếu `window == 0`.
    pub fn go_back_n(total: u32, window: u32, lost: &[u32]) -> TransferResult {
        if total == 0 || window == 0 {
            return TransferResult {
                delivered: Vec::new(),
                send_count: 0,
            };
        }
        let mut delivered = Vec::new();
        let mut send_count = 0usize;
        let mut base = 0u32;
        let mut pending_losses: VecDeque<u32> = lost.iter().copied().collect();

        while base < total {
            let mut first_lost = None;
            for seq in base..(base + window).min(total) {
                send_count += 1;
                if first_lost.is_some() {
                    continue;
                }
                if pending_losses.front() == Some(&seq) {
                    pending_losses.pop_front();
                    first_lost = Some(seq);
                    continue;
                }
                delivered.push(seq);
            }
            base = match first_lost {
                Some(seq) => seq,
                None => (base + window).min(total),
            };
        }
        TransferResult {
            delivered,
            send_count,
        }
    }
}

pub use congestion::{
    CongestionControl, CongestionPhase, jain_fairness_index, simulate_aimd_vs_mimd,
};
pub use dns::{DnsRecord, DnsResolution, DnsServer};
pub use error::NetError;
pub use http::{HttpMethod, HttpRequest, HttpResponse, estimate_http_page_rtts};
pub use integrity::{checksum, crc32_ieee, tcp_pseudo_checksum, verify_checksum};
pub use routing::{RouteEntry, Subnet, match_route, match_route_with_metric};
pub use sliding_window::{TransferResult, go_back_n};
pub use tcp::{
    TcpEvent, TcpState, nagle_delayed_ack_stall_ms, run_session, trace_session, transition,
};
pub use wire::{
    DecapsulatedWire, ETHERTYPE_IPV4, EthernetFrame, IP_PROTO_TCP, IP_PROTO_UDP, Ipv4Header, Layer,
    Packet, TcpFlags, TcpHeader, decapsulate_wire, encapsulate, encapsulate_wire,
};

fn main() {
    println!("══════════════════════════════════════════════════════════════════════");
    println!("  CHƯƠNG 65: MẠNG MÁY TÍNH & GIAO THỨC — TỪ BIT TRÊN DÂY TỚI HTTP   ");
    println!("══════════════════════════════════════════════════════════════════════");

    println!("\n1. ĐÓNG GÓI ĐƠN GIẢN & BÓC TÁCH DÂY THẬT L2 -> L3 -> L4 -> L7");
    let pkt = encapsulate(b"hello");
    println!(
        "   {} — {} byte cho 5 byte tải trọng ({}% bao bì)",
        pkt.layer,
        pkt.size(),
        pkt.overhead_percent(5)
    );

    let req = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/orders".into(),
        host: "shop.example.vn".into(),
        headers: vec![("User-Agent".into(), "rust-ch65".into())],
        body: b"{\"sku\":42}".to_vec(),
    };
    let req_wire = req.encode();
    let ip_hdr = Ipv4Header::new([192, 168, 1, 10], [203, 0, 113, 7], 64, IP_PROTO_TCP);
    let tcp_hdr = TcpHeader::new(51515, 80, 1000, 1, TcpFlags::PSH | TcpFlags::ACK, 65535);
    let frame = encapsulate_wire(
        [0x02, 0x00, 0x00, 0x00, 0x00, 0x01],
        [0x02, 0x00, 0x00, 0x00, 0x00, 0x02],
        ip_hdr,
        tcp_hdr,
        &req_wire,
    )
    .expect("đóng gói khung dây hợp lệ");
    let decoded = decapsulate_wire(&frame).expect("bóc tách zero-copy phải qua mọi checksum");
    let (parsed_req, consumed) = HttpRequest::parse(decoded.app_payload).expect("HTTP hợp lệ");
    println!(
        "   Khung Ethernet {}B (FCS 0x{:08X}, UDP proto={}, IP TTL={}) -> HTTP {} {} ({}B)",
        frame.len(),
        decoded.eth.fcs,
        IP_PROTO_UDP,
        decoded.ip.ttl,
        parsed_req.method.as_str(),
        parsed_req.path,
        consumed
    );

    let resp = HttpResponse {
        status_code: 200,
        reason: "OK".into(),
        headers: vec![("Connection".into(), "keep-alive".into())],
        body: b"created".to_vec(),
    };
    let resp_bytes = resp.encode();
    let (parsed_resp, _) = HttpResponse::parse(&resp_bytes).unwrap();
    println!(
        "   HTTP Response {} {} | 5 tài nguyên: Keep-Alive={} RTT vs Đóng từng kết nối={} RTT",
        parsed_resp.status_code,
        parsed_resp.reason,
        estimate_http_page_rtts(5, true, true),
        estimate_http_page_rtts(5, false, true)
    );

    println!("\n2. MÁY TRẠNG THÁI TCP & TƯƠNG TÁC NAGLE + DELAYED ACK");
    let trace = trace_session(
        TcpState::Closed,
        &[
            TcpEvent::ActiveOpen,
            TcpEvent::RecvSynAck,
            TcpEvent::AppClose,
            TcpEvent::RecvAck,
            TcpEvent::RecvFin,
            TcpEvent::Timeout,
        ],
    )
    .unwrap();
    println!(
        "   Vòng đời đầy đủ ({} bước) từ Closed -> TimeWait -> Closed",
        trace.len()
    );
    let _ = run_session(
        TcpState::Closed,
        &[TcpEvent::PassiveOpen, TcpEvent::RecvSyn],
    );
    println!(
        "   Ghi rời [18B, 5B] Nagle ON = {} ms nghẽn | TCP_NODELAY = {} ms",
        nagle_delayed_ack_stall_ms(true, true, &[18, 5], 1460, 40),
        nagle_delayed_ack_stall_ms(false, true, &[18, 5], 1460, 40)
    );

    println!("\n3. ĐIỀU KHIỂN TẮC NGHẼN & HỘI TỤ CÔNG BẰNG AIMD vs MIMD");
    let mut cc = CongestionControl::new(16.0);
    for _ in 0..5 {
        cc.on_ack();
    }
    cc.on_triple_dup_ack();
    cc.on_timeout();
    let aimd = simulate_aimd_vs_mimd(18.0, 2.0, 20.0, 40, None);
    let mimd = simulate_aimd_vs_mimd(18.0, 2.0, 20.0, 40, Some(1.25));
    let last_a = aimd.last().unwrap();
    let last_m = mimd.last().unwrap();
    println!(
        "   AIMD (18,2) -> ({:.2}, {:.2}), Jain={:.4} | MIMD -> ({:.2}, {:.2}), Jain={:.4}",
        last_a.0,
        last_a.1,
        jain_fairness_index(&[last_a.0, last_a.1]),
        last_m.0,
        last_m.1,
        jain_fairness_index(&[last_m.0, last_m.1])
    );

    println!("\n4. CHECKSUM RFC 1071 vs CRC-32 & ĐỊNH TUYẾN CIDR");
    let sample_a = [0x11u8, 0x22, 0x33, 0x44];
    let sample_b = [0x33u8, 0x44, 0x11, 0x22];
    println!(
        "   Hoán vị 16-bit: RFC1071 trùng ({:#06X} == {:#06X}) | CRC32 phân biệt ({:#010X} != {:#010X})",
        checksum(&sample_a),
        checksum(&sample_b),
        crc32_ieee(&sample_a),
        crc32_ieee(&sample_b)
    );
    let sub = Subnet::try_parse("192.168.10.130/26").unwrap();
    println!(
        "   {}/26 canonical={} dải máy [{}..{}]",
        Subnet::display(sub.network_address()),
        sub.is_canonical(),
        Subnet::display(sub.first_host().unwrap()),
        Subnet::display(sub.last_host().unwrap())
    );
    let table = [
        (Subnet::parse("0.0.0.0/0").unwrap(), "default"),
        (Subnet::parse("10.1.2.0/24").unwrap(), "eth2"),
    ];
    let routes_metric = [
        RouteEntry {
            prefix: Subnet::parse("10.1.0.0/16").unwrap(),
            iface: "wan-backup",
            metric: 200,
        },
        RouteEntry {
            prefix: Subnet::parse("10.1.0.0/16").unwrap(),
            iface: "lan-primary",
            metric: 10,
        },
    ];
    let target = Subnet::parse("10.1.2.5/32").unwrap().address;
    println!(
        "   Route 10.1.2.5 -> {} | cùng tiền tố chọn metric thấp -> {}",
        match_route(&table, target).unwrap(),
        match_route_with_metric(&routes_metric, target)
            .unwrap()
            .iface
    );

    println!("\n5. DNS & CỬA SỔ TRƯỢT GO-BACK-N");
    let dns = DnsServer {
        records: vec![
            (
                "www.example.vn".into(),
                DnsRecord::CNAME("edge.example.vn".into()),
            ),
            ("edge.example.vn".into(), DnsRecord::A("203.0.113.7".into())),
        ],
    };
    let res = dns.resolve_trace("WWW.Example.VN.").unwrap();
    let _ = dns.resolve("www.example.vn");
    let gbn = go_back_n(10, 4, &[2, 6]);
    println!(
        "   DNS hops {:?} -> {} | Go-Back-N 10 gói gửi {} lần",
        res.hops, res.ip, gbn.send_count
    );
    let _ = HttpRequest::new_get("example.vn", "/");
}

#[cfg(test)]
mod tests {
    use super::*;
    use TcpEvent::*;
    use TcpState::*;

    #[test]
    fn t01_encapsulation_overhead_is_72_bytes() {
        let g = encapsulate(b"hello");
        assert_eq!(g.layer, Layer::DataLink);
        assert_eq!(g.size(), 77);
        assert_eq!(g.overhead_percent(5), 93);
    }

    #[test]
    fn t02_payload_survives_decapsulation() {
        let g = encapsulate(b"hello");
        assert!(g.serialize().ends_with(b"hello"));
    }

    #[test]
    fn t03_wire_encapsulate_and_zero_copy_decapsulate_roundtrip() {
        let req = HttpRequest::new_get("api.rust-lang.org", "/health");
        let req_bytes = req.encode();
        let ip = Ipv4Header::new([10, 0, 0, 5], [93, 184, 216, 34], 64, IP_PROTO_TCP);
        let tcp = TcpHeader::new(49152, 80, 12345, 0, TcpFlags::PSH | TcpFlags::ACK, 64240);
        let frame = encapsulate_wire(
            [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0x01],
            [0x11, 0x22, 0x33, 0x44, 0x55, 0x02],
            ip,
            tcp,
            &req_bytes,
        )
        .unwrap();

        let dec = decapsulate_wire(&frame).unwrap();
        assert_eq!(dec.ip.src, [10, 0, 0, 5]);
        assert_eq!(dec.tcp.dst_port, 80);
        let (parsed, used) = HttpRequest::parse(dec.app_payload).unwrap();
        assert_eq!(parsed.host, "api.rust-lang.org");
        assert_eq!(parsed.path, "/health");
        assert_eq!(used, req_bytes.len());
    }

    #[test]
    fn t04_wire_strips_ethernet_min_padding_using_ipv4_total_len() {
        let ip = Ipv4Header::new([10, 0, 0, 1], [10, 0, 0, 2], 64, IP_PROTO_TCP);
        let tcp = TcpHeader::new(1234, 80, 1, 1, TcpFlags::ACK, 1024);
        // Payload HTTP chỉ 2 byte -> tổng IP+TCP = 42 byte < 46 byte tối thiểu Ethernet -> có 4 byte đệm 0!
        let frame = encapsulate_wire([1; 6], [2; 6], ip, tcp, b"OK").unwrap();
        assert_eq!(frame.len(), 64); // 14 + 46 + 4 = 64 byte Ethernet tối thiểu!
        let dec = decapsulate_wire(&frame).unwrap();
        assert_eq!(dec.app_payload, b"OK");
    }

    #[test]
    fn t05_wire_detects_corrupted_fcs_and_ipv4_and_tcp_checksums() {
        let ip = Ipv4Header::new([10, 0, 0, 1], [10, 0, 0, 2], 64, IP_PROTO_TCP);
        let tcp = TcpHeader::new(1234, 80, 1, 1, TcpFlags::SYN, 1024);
        let mut frame = encapsulate_wire([1; 6], [2; 6], ip, tcp, b"payload").unwrap();

        // Hỏng 1 bit trong phần IPv4 khiến L2 FCS bắt lỗi trước tiên
        frame[20] ^= 0x01;
        assert!(matches!(
            decapsulate_wire(&frame),
            Err(NetError::FcsMismatch { .. })
        ));

        // Tách riêng tầng IPv4 và giả mạo IP nguồn làm hỏng TCP pseudo-header checksum
        let seg = tcp.encode(ip.src, ip.dst, b"payload").unwrap();
        let err = TcpHeader::parse([10, 0, 0, 99], ip.dst, &seg).unwrap_err();
        assert!(matches!(
            err,
            NetError::ChecksumMismatch {
                layer: Layer::Transport,
                ..
            }
        ));
    }

    #[test]
    fn t06_wire_rejects_malicious_ihl_or_truncated_total_len() {
        let ip = Ipv4Header::new([1, 1, 1, 1], [8, 8, 8, 8], 64, IP_PROTO_TCP);
        let mut raw = ip.encode(b"hello").unwrap();
        raw[0] = 0x42; // version=4, IHL=2 (< 5 -> bất hợp pháp!)
        assert!(matches!(
            Ipv4Header::parse(&raw),
            Err(NetError::InvalidField {
                layer: Layer::Network,
                field: "ihl",
                ..
            })
        ));
    }

    #[test]
    fn t07_three_way_handshake_client_and_server() {
        assert_eq!(
            run_session(Closed, &[ActiveOpen, RecvSynAck]),
            Ok(Established)
        );
        assert_eq!(
            run_session(Closed, &[PassiveOpen, RecvSyn, RecvAck]),
            Ok(Established)
        );
    }

    #[test]
    fn t08_active_vs_passive_and_simultaneous_close() {
        let active = run_session(
            Closed,
            &[ActiveOpen, RecvSynAck, AppClose, RecvAck, RecvFin],
        );
        assert_eq!(active, Ok(TimeWait));
        assert_eq!(transition(TimeWait, Timeout), Some(Closed));

        let passive = run_session(Closed, &[PassiveOpen, RecvSyn, RecvAck, RecvFin, AppClose]);
        assert_eq!(passive, Ok(LastAck));
        assert_eq!(transition(LastAck, RecvAck), Some(Closed));

        let sim = run_session(Established, &[AppClose, RecvFin, RecvAck]);
        assert_eq!(sim, Ok(TimeWait));
    }

    #[test]
    fn t09_invalid_tcp_event_reports_exact_step() {
        let err = trace_session(Closed, &[ActiveOpen, RecvAck]).unwrap_err();
        assert_eq!(
            err,
            NetError::InvalidTcpTransition {
                step: 1,
                state: SynSent,
                event: RecvAck
            }
        );
    }

    #[test]
    fn t10_nagle_and_delayed_ack_interaction_stall() {
        // Viết tách 2 mảnh nhỏ < MSS 1460 với cả Nagle & Delayed ACK -> dính 40 ms stall!
        assert_eq!(
            nagle_delayed_ack_stall_ms(true, true, &[18, 5], 1460, 40),
            40
        );
        // Gộp lại thành 1 lần write [23] hoặc tắt Nagle (TCP_NODELAY) -> 0 ms!
        assert_eq!(nagle_delayed_ack_stall_ms(true, true, &[23], 1460, 40), 0);
        assert_eq!(
            nagle_delayed_ack_stall_ms(false, true, &[18, 5], 1460, 40),
            0
        );
    }

    #[test]
    fn t11_slow_start_doubles_then_switches_to_additive_increase() {
        let mut cc = CongestionControl::new(16.0);
        for _ in 0..4 {
            cc.on_ack();
        }
        assert_eq!(&cc.history[..], &[1.0, 2.0, 4.0, 8.0, 16.0]);
        assert_eq!(cc.phase, CongestionPhase::CongestionAvoidance);
        for _ in 0..6 {
            cc.on_ack();
        }
        assert_eq!(cc.cwnd, 22.0);
    }

    #[test]
    fn t12_timeout_vs_triple_dup_ack_recovery() {
        let mut a = CongestionControl::new(64.0);
        for _ in 0..5 {
            a.on_ack();
        }
        let mut b = a.clone();
        a.on_triple_dup_ack();
        b.on_timeout();
        assert_eq!(a.cwnd, 16.0);
        assert_eq!(a.phase, CongestionPhase::CongestionAvoidance);
        assert_eq!(b.cwnd, 1.0);
        assert_eq!(b.phase, CongestionPhase::SlowStart);
    }

    #[test]
    fn t13_aimd_converges_to_fairness_while_mimd_preserves_skew() {
        let aimd = simulate_aimd_vs_mimd(18.0, 2.0, 20.0, 60, None);
        let mimd = simulate_aimd_vs_mimd(18.0, 2.0, 20.0, 60, Some(1.25));

        let (a_end, b_end) = *aimd.last().unwrap();
        let (ma_end, mb_end) = *mimd.last().unwrap();

        assert!(jain_fairness_index(&[a_end, b_end]) > 0.99);
        assert!((ma_end / mb_end - 9.0).abs() < 1e-6);
        assert!(jain_fairness_index(&[ma_end, mb_end]) < 0.65);
    }

    #[test]
    fn t14_rfc1071_checksum_properties_and_odd_length() {
        let odd = [0x45u8, 0x00, 0x00, 0x3c, 0x1c];
        let cs = checksum(&odd);
        let mut padded_with_cs = vec![0x45u8, 0x00, 0x00, 0x3c, 0x1c, 0x00];
        padded_with_cs.extend_from_slice(&cs.to_be_bytes());
        assert!(verify_checksum(&padded_with_cs));
    }

    #[test]
    fn t15_crc32_standard_vector_and_transposition_detection() {
        // Vector kiểm chứng chuẩn IEEE 802.3 cho "123456789" là 0xCBF43926
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);

        let a = [0x11u8, 0x22, 0x33, 0x44];
        let b = [0x33u8, 0x44, 0x11, 0x22];
        assert_eq!(checksum(&a), checksum(&b), "RFC 1071 bỏ sót hoán vị 16-bit");
        assert_ne!(crc32_ieee(&a), crc32_ieee(&b), "CRC-32 bắt gọn hoán vị");
    }

    #[test]
    fn t16_cidr_computes_network_broadcast_and_host_bounds() {
        let sub = Subnet::try_parse("192.168.10.130/26").unwrap();
        assert!(!sub.is_canonical());
        assert_eq!(Subnet::display(sub.network_address()), "192.168.10.128");
        assert_eq!(Subnet::display(sub.first_host().unwrap()), "192.168.10.129");
        assert_eq!(Subnet::display(sub.last_host().unwrap()), "192.168.10.190");
        assert_eq!(Subnet::display(sub.broadcast()), "192.168.10.191");
        assert_eq!(sub.usable_hosts(), 62);
    }

    #[test]
    fn t17_cidr_edge_cases_and_invalid_inputs() {
        assert_eq!(Subnet::parse("10.0.0.1/32").unwrap().usable_hosts(), 1);
        assert_eq!(Subnet::parse("10.0.0.0/31").unwrap().usable_hosts(), 2);
        assert_eq!(Subnet::parse("0.0.0.0/0").unwrap().mask(), 0);
        assert!(matches!(
            Subnet::try_parse("10.0.0.0/33"),
            Err(NetError::InvalidSubnet(_))
        ));
        assert!(Subnet::parse("10.0.0/24").is_none());
        assert!(Subnet::parse("10.0.0.1.2/24").is_none());
    }

    #[test]
    fn t18_longest_prefix_match_and_metric_tie_break() {
        let table = [
            (Subnet::parse("0.0.0.0/0").unwrap(), "default"),
            (Subnet::parse("10.0.0.0/8").unwrap(), "eth0"),
            (Subnet::parse("10.1.0.0/16").unwrap(), "eth1"),
            (Subnet::parse("10.1.2.0/24").unwrap(), "eth2"),
        ];
        let ip = |s: &str| Subnet::parse(&format!("{s}/32")).unwrap().address;
        assert_eq!(match_route(&table, ip("10.1.2.5")), Some("eth2"));
        assert_eq!(match_route(&table, ip("10.1.9.9")), Some("eth1"));
        assert_eq!(match_route(&table, ip("8.8.8.8")), Some("default"));

        let metric_table = [
            RouteEntry {
                prefix: Subnet::parse("10.1.0.0/16").unwrap(),
                iface: "slow-link",
                metric: 100,
            },
            RouteEntry {
                prefix: Subnet::parse("10.1.0.0/16").unwrap(),
                iface: "fast-link",
                metric: 10,
            },
        ];
        assert_eq!(
            match_route_with_metric(&metric_table, ip("10.1.5.5"))
                .unwrap()
                .iface,
            "fast-link"
        );
    }

    #[test]
    fn t19_dns_follows_cname_normalizes_case_and_breaks_loops() {
        let d = DnsServer {
            records: vec![
                ("a.vn".into(), DnsRecord::CNAME("b.vn".into())),
                ("b.vn".into(), DnsRecord::CNAME("c.vn".into())),
                ("c.vn".into(), DnsRecord::A("1.2.3.4".into())),
                ("v6.vn".into(), DnsRecord::AAAA("2001:db8::1".into())),
                ("sub.vn".into(), DnsRecord::NS("ns1.sub.vn".into())),
                ("x.vn".into(), DnsRecord::CNAME("y.vn".into())),
                ("y.vn".into(), DnsRecord::CNAME("x.vn".into())),
            ],
        };
        let trace = d.resolve_trace("A.VN.").unwrap();
        assert_eq!(trace.ip, "1.2.3.4");
        assert_eq!(trace.hops, vec!["a.vn", "b.vn", "c.vn"]);
        assert_eq!(d.resolve("v6.vn").unwrap(), "2001:db8::1");
        assert!(d.resolve("sub.vn").unwrap_err().contains("ns1.sub.vn"));
        assert!(d.resolve("x.vn").unwrap_err().contains("vòng lặp"));
        assert!(d.resolve("none.vn").unwrap_err().contains("NXDOMAIN"));
    }

    #[test]
    fn t20_http11_request_and_response_stream_framing() {
        let req1 = HttpRequest::new_get("example.vn", "/index.html");
        let req2 = HttpRequest {
            method: HttpMethod::Post,
            path: "/submit".into(),
            host: "example.vn".into(),
            headers: vec![],
            body: b"abc=123".to_vec(),
        };
        let mut stream = req1.encode();
        stream.extend_from_slice(&req2.encode());

        let (p1, n1) = HttpRequest::parse(&stream).unwrap();
        let (p2, n2) = HttpRequest::parse(&stream[n1..]).unwrap();
        assert_eq!(n1 + n2, stream.len());
        assert_eq!(p1.path, "/index.html");
        assert_eq!(p2.body, b"abc=123");

        let resp = HttpResponse {
            status_code: 201,
            reason: "Created".into(),
            headers: vec![],
            body: b"ok".to_vec(),
        };
        let raw_resp = resp.encode();
        let (pr, used) = HttpResponse::parse(&raw_resp).unwrap();
        assert_eq!(used, raw_resp.len());
        assert_eq!(pr.status_code, 201);
        assert_eq!(pr.body, b"ok");
    }

    #[test]
    fn t21_http11_rejects_missing_host_and_truncated_body() {
        let missing_host = b"GET / HTTP/1.1\r\nUser-Agent: test\r\n\r\n";
        assert!(matches!(
            HttpRequest::parse(missing_host),
            Err(NetError::HttpParseError(_))
        ));

        let partial = b"POST /x HTTP/1.1\r\nHost: a.vn\r\nContent-Length: 10\r\n\r\nhi";
        assert!(matches!(
            HttpRequest::parse(partial),
            Err(NetError::TruncatedFrame {
                layer: Layer::Application,
                ..
            })
        ));
    }

    #[test]
    fn t22_http_page_rtt_savings_with_keep_alive() {
        // 10 tài nguyên với TLS 1.3: keep-alive = 1 DNS + 1 TCP + 1 TLS + 10 req = 13 RTT
        // Không keep-alive = 4 + 9*(1 TCP + 1 TLS + 1 req) = 31 RTT
        assert_eq!(estimate_http_page_rtts(10, true, true), 13);
        assert_eq!(estimate_http_page_rtts(10, false, true), 31);
        assert_eq!(estimate_http_page_rtts(0, true, true), 0);
    }

    #[test]
    fn t23_go_back_n_delivers_all_and_handles_zero_window() {
        let clean = go_back_n(10, 4, &[]);
        assert_eq!(clean.delivered, (0..10).collect::<Vec<_>>());
        assert_eq!(clean.send_count, 10);

        let lossy = go_back_n(10, 4, &[2, 6]);
        assert_eq!(lossy.delivered, (0..10).collect::<Vec<_>>());
        assert_eq!(lossy.send_count, 16);

        let empty = go_back_n(10, 0, &[]);
        assert!(empty.delivered.is_empty());
        assert_eq!(empty.send_count, 0);
    }

    #[test]
    fn t24_packet_overhead_scales_down_with_larger_payload() {
        let small = encapsulate(b"hi");
        let large = encapsulate(&[b'x'; 1400]);
        assert!(small.overhead_percent(2) > 90);
        assert!(large.overhead_percent(1400) < 6);
    }

    #[test]
    fn t25_wire_rejects_truncated_and_wrong_ethertype_or_ip_version() {
        assert!(matches!(
            EthernetFrame::parse_with_fcs(&[0u8; 10]),
            Err(NetError::TruncatedFrame {
                layer: Layer::DataLink,
                ..
            })
        ));

        let arp_frame = EthernetFrame::encode_with_fcs([0xFF; 6], [1; 6], 0x0806, &[0u8; 28]);
        assert!(matches!(
            decapsulate_wire(&arp_frame),
            Err(NetError::InvalidField {
                layer: Layer::DataLink,
                field: "ethertype",
                ..
            })
        ));

        let mut v6_bytes = [0u8; 20];
        v6_bytes[0] = 0x60; // version 6 instead of 4
        assert!(matches!(
            Ipv4Header::parse(&v6_bytes),
            Err(NetError::InvalidField {
                layer: Layer::Network,
                field: "version",
                ..
            })
        ));
    }

    #[test]
    fn t26_net_error_display_and_nagle_multi_write_chain() {
        // 3 ghi nhỏ liên tiếp -> 2 lần nghẽn Delayed ACK (giữa ghi 1->2 và 2->3)
        assert_eq!(
            nagle_delayed_ack_stall_ms(true, true, &[18, 5, 10], 1460, 40),
            80
        );
        let msg = NetError::InvalidSubnet("bad cidr".into()).to_string();
        assert!(msg.contains("CIDR"));
        assert!(msg.contains("bad cidr"));
    }
}
