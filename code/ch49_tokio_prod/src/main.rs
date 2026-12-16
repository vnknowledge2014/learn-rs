#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Semaphore, mpsc, oneshot, watch};

pub const MAX_FRAME_BYTES: usize = 64 * 1024;

#[derive(Debug, Error)]
pub enum ProdAsyncError {
    #[error("lỗi I/O mạng/luồng: {0}")]
    Io(#[from] io::Error),
    #[error("kích thước khung vượt ngưỡng {size} > {max}")]
    FrameTooLarge { size: usize, max: usize },
    #[error("lỗi JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("hòm thư actor đã đầy (backpressure)")]
    MailboxFull,
    #[error("actor đã đóng hoặc hủy yêu cầu")]
    ChannelClosed,
    #[error("hết thời gian chờ ({0:?})")]
    TimedOut(Duration),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RpcRequest {
    pub id: u64,
    pub op: String,
    pub payload: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RpcResponse {
    pub id: u64,
    pub ok: bool,
    pub value: i64,
    pub worker_inflight: usize,
}

pub async fn write_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    bytes: &[u8],
) -> Result<(), ProdAsyncError> {
    if bytes.len() > MAX_FRAME_BYTES {
        return Err(ProdAsyncError::FrameTooLarge {
            size: bytes.len(),
            max: MAX_FRAME_BYTES,
        });
    }
    let len_be = (bytes.len() as u32).to_be_bytes();
    writer.write_all(&len_be).await?;
    writer.write_all(bytes).await?;
    writer.flush().await?;
    Ok(())
}

pub async fn read_frame<R: AsyncRead + Unpin>(
    reader: &mut R,
) -> Result<Option<Vec<u8>>, ProdAsyncError> {
    let mut hdr = [0u8; 4];
    match reader.read_exact(&mut hdr).await {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(ProdAsyncError::Io(e)),
    }
    let len = u32::from_be_bytes(hdr) as usize;
    if len > MAX_FRAME_BYTES {
        return Err(ProdAsyncError::FrameTooLarge {
            size: len,
            max: MAX_FRAME_BYTES,
        });
    }
    let mut payload = vec![0u8; len];
    reader.read_exact(&mut payload).await?;
    Ok(Some(payload))
}

/// Bộ đệm đọc dòng an toàn hủy cho `tokio::select!`: giữ các byte đã đọc dở bên trong `self`
/// nên khi nhánh khác của `select!` thắng giữa chừng, không bao giờ làm mất dữ liệu byte đã nhận.
pub struct CancelSafeLineReader<R> {
    reader: R,
    buf: Vec<u8>,
}

impl<R: AsyncRead + Unpin> CancelSafeLineReader<R> {
    pub fn new(reader: R) -> Self {
        Self {
            reader,
            buf: Vec::with_capacity(256),
        }
    }

    pub fn buffered_len(&self) -> usize {
        self.buf.len()
    }

    pub async fn read_line_cancel_safe(&mut self) -> Result<Option<String>, ProdAsyncError> {
        loop {
            if let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
                let line_bytes: Vec<u8> = self.buf.drain(..=pos).collect();
                let s = String::from_utf8_lossy(&line_bytes[..line_bytes.len() - 1])
                    .trim_end_matches('\r')
                    .to_string();
                return Ok(Some(s));
            }
            let n = self.reader.read_buf(&mut self.buf).await?;
            if n == 0 {
                if self.buf.is_empty() {
                    return Ok(None);
                }
                let tail = std::mem::take(&mut self.buf);
                return Ok(Some(String::from_utf8_lossy(&tail).to_string()));
            }
        }
    }
}

struct ActorJob {
    req: RpcRequest,
    reply: oneshot::Sender<RpcResponse>,
}

#[derive(Clone)]
pub struct BoundedActorHandle {
    tx: mpsc::Sender<ActorJob>,
    max_observed_inflight: Arc<AtomicUsize>,
}

impl BoundedActorHandle {
    pub fn try_dispatch(
        &self,
        req: RpcRequest,
    ) -> Result<oneshot::Receiver<RpcResponse>, ProdAsyncError> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.tx
            .try_send(ActorJob {
                req,
                reply: reply_tx,
            })
            .map_err(|_| ProdAsyncError::MailboxFull)?;
        Ok(reply_rx)
    }

    pub async fn dispatch(
        &self,
        req: RpcRequest,
        timeout_dur: Duration,
    ) -> Result<RpcResponse, ProdAsyncError> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.tx
            .send(ActorJob {
                req,
                reply: reply_tx,
            })
            .await
            .map_err(|_| ProdAsyncError::ChannelClosed)?;
        match tokio::time::timeout(timeout_dur, reply_rx).await {
            Ok(Ok(resp)) => Ok(resp),
            Ok(Err(_)) => Err(ProdAsyncError::ChannelClosed),
            Err(_) => Err(ProdAsyncError::TimedOut(timeout_dur)),
        }
    }

    pub fn max_observed_inflight(&self) -> usize {
        self.max_observed_inflight.load(Ordering::Acquire)
    }
}

pub fn spawn_bounded_worker_actor(
    mailbox_cap: usize,
    max_concurrency: usize,
    work_delay: Duration,
    mut shutdown: watch::Receiver<bool>,
) -> (BoundedActorHandle, tokio::task::JoinHandle<usize>) {
    let (tx, mut rx) = mpsc::channel::<ActorJob>(mailbox_cap.max(1));
    let sem = Arc::new(Semaphore::new(max_concurrency.max(1)));
    let current_inflight = Arc::new(AtomicUsize::new(0));
    let max_observed_inflight = Arc::new(AtomicUsize::new(0));
    let max_obs_clone = Arc::clone(&max_observed_inflight);

    let join = tokio::spawn(async move {
        let mut store: HashMap<String, i64> = HashMap::new();
        let mut processed = 0usize;
        let mut inflight_handles = Vec::new();

        loop {
            tokio::select! {
                maybe_job = rx.recv() => {
                    match maybe_job {
                        Some(job) => {
                            if let Ok(permit) = sem.clone().acquire_owned().await {
                                let cur_ref = Arc::clone(&current_inflight);
                                let max_ref = Arc::clone(&max_obs_clone);
                                let prev_val = *store.get(&job.req.op).unwrap_or(&0);
                                let next_val = match job.req.op.as_str() {
                                    "double" => job.req.payload.saturating_mul(2),
                                    "accum" => {
                                        let updated = prev_val.saturating_add(job.req.payload);
                                        store.insert(job.req.op.clone(), updated);
                                        updated
                                    }
                                    "slow_double" => job.req.payload.saturating_mul(2),
                                    _ => job.req.payload.saturating_add(1),
                                };
                                processed += 1;
                                let h = tokio::spawn(async move {
                                    let _permit = permit;
                                    let active = cur_ref.fetch_add(1, Ordering::AcqRel) + 1;
                                    max_ref.fetch_max(active, Ordering::AcqRel);
                                    if !work_delay.is_zero() {
                                        tokio::time::sleep(work_delay).await;
                                    }
                                    let resp = RpcResponse {
                                        id: job.req.id,
                                        ok: true,
                                        value: next_val,
                                        worker_inflight: active,
                                    };
                                    cur_ref.fetch_sub(1, Ordering::AcqRel);
                                    let _ = job.reply.send(resp);
                                });
                                inflight_handles.push(h);
                            }
                        }
                        None => break,
                    }
                }
                res = shutdown.changed() => {
                    if res.is_ok() && *shutdown.borrow() {
                        rx.close();
                        // Drain remaining queued jobs inside bounded mailbox cleanly
                        while let Some(job) = rx.recv().await {
                            if let Ok(permit) = sem.clone().acquire_owned().await {
                                let val = job.req.payload.saturating_mul(2);
                                processed += 1;
                                let _ = job.reply.send(RpcResponse {
                                    id: job.req.id,
                                    ok: true,
                                    value: val,
                                    worker_inflight: 1,
                                });
                                drop(permit);
                            }
                        }
                        break;
                    }
                }
            }
        }

        for h in inflight_handles {
            let _ = h.await;
        }
        processed
    });

    (
        BoundedActorHandle {
            tx,
            max_observed_inflight,
        },
        join,
    )
}

#[tracing::instrument(skip(stream, actor))]
async fn handle_tcp_conn(
    mut stream: TcpStream,
    actor: BoundedActorHandle,
    timeout_dur: Duration,
) -> Result<(), ProdAsyncError> {
    while let Some(raw) = read_frame(&mut stream).await? {
        let req: RpcRequest = serde_json::from_slice(&raw)?;
        let resp = actor.dispatch(req, timeout_dur).await?;
        let out = serde_json::to_vec(&resp)?;
        write_frame(&mut stream, &out).await?;
    }
    Ok(())
}

pub async fn start_tcp_server(
    actor: BoundedActorHandle,
    mut shutdown: watch::Receiver<bool>,
) -> Result<(SocketAddr, tokio::task::JoinHandle<()>), ProdAsyncError> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;

    let handle = tokio::spawn(async move {
        let mut conn_tasks = Vec::new();
        loop {
            tokio::select! {
                accepted = listener.accept() => {
                    match accepted {
                        Ok((stream, _peer)) => {
                            let actor_c = actor.clone();
                            conn_tasks.push(tokio::spawn(async move {
                                let _ = handle_tcp_conn(stream, actor_c, Duration::from_secs(2)).await;
                            }));
                        }
                        Err(_) => break,
                    }
                }
                res = shutdown.changed() => {
                    if res.is_ok() && *shutdown.borrow() {
                        break;
                    }
                }
            }
        }
        for t in conn_tasks {
            let _ = t.await;
        }
    });

    Ok((addr, handle))
}

pub async fn send_tcp_rpc(
    addr: SocketAddr,
    req: &RpcRequest,
    timeout_dur: Duration,
) -> Result<RpcResponse, ProdAsyncError> {
    let fut = async {
        let mut stream = TcpStream::connect(addr).await?;
        let payload = serde_json::to_vec(req)?;
        write_frame(&mut stream, &payload).await?;
        let raw_resp = read_frame(&mut stream)
            .await?
            .ok_or(ProdAsyncError::ChannelClosed)?;
        let resp: RpcResponse = serde_json::from_slice(&raw_resp)?;
        Ok::<RpcResponse, ProdAsyncError>(resp)
    };
    tokio::time::timeout(timeout_dur, fut)
        .await
        .map_err(|_| ProdAsyncError::TimedOut(timeout_dur))?
}

#[tokio::main]
async fn main() -> Result<(), ProdAsyncError> {
    let _ = tracing_subscriber::fmt().with_target(false).try_init();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let (actor, actor_join) =
        spawn_bounded_worker_actor(16, 4, Duration::from_millis(1), shutdown_rx.clone());
    let (addr, server_join) = start_tcp_server(actor, shutdown_rx).await?;

    let resp = send_tcp_rpc(
        addr,
        &RpcRequest {
            id: 1,
            op: "double".to_string(),
            payload: 21,
        },
        Duration::from_secs(2),
    )
    .await?;
    println!("ch49_tokio_prod loopback RPC -> value={}", resp.value);

    let _ = shutdown_tx.send(true);
    let _ = server_join.await;
    let _ = actor_join.await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::duplex;

    #[tokio::test]
    async fn frame_roundtrip_over_duplex() {
        let (mut a, mut b) = duplex(1024);
        write_frame(&mut a, b"hello tokio").await.unwrap();
        drop(a);
        let got = read_frame(&mut b).await.unwrap().unwrap();
        assert_eq!(got, b"hello tokio");
        assert!(read_frame(&mut b).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn write_frame_rejects_oversized_payload() {
        let (mut a, _b) = duplex(1024);
        let big = vec![b'x'; MAX_FRAME_BYTES + 1];
        let err = write_frame(&mut a, &big).await.unwrap_err();
        assert!(matches!(err, ProdAsyncError::FrameTooLarge { .. }));
    }

    #[tokio::test]
    async fn read_frame_rejects_oversized_header() {
        let (mut a, mut b) = duplex(128);
        let len_be = ((MAX_FRAME_BYTES as u32) + 100).to_be_bytes();
        a.write_all(&len_be).await.unwrap();
        let err = read_frame(&mut b).await.unwrap_err();
        assert!(matches!(err, ProdAsyncError::FrameTooLarge { .. }));
    }

    #[tokio::test]
    async fn cancel_safe_line_reader_preserves_partial_bytes_across_select() {
        let (mut tx, rx) = duplex(128);
        let mut line_reader = CancelSafeLineReader::new(rx);

        tx.write_all(b"partial_").await.unwrap();

        tokio::select! {
            _ = line_reader.read_line_cancel_safe() => panic!("incomplete line must wait"),
            _ = tokio::time::sleep(Duration::from_millis(15)) => {}
        }

        // Key guarantee: buffered bytes survive when select! cancels the branch!
        assert!(line_reader.buffered_len() > 0);
        tx.write_all(b"complete\n").await.unwrap();
        let line = line_reader.read_line_cancel_safe().await.unwrap().unwrap();
        assert_eq!(line, "partial_complete");
    }

    #[tokio::test]
    async fn cancel_safe_line_reader_handles_crlf_and_eof_tail() {
        let (mut tx, rx) = duplex(128);
        let mut reader = CancelSafeLineReader::new(rx);
        tx.write_all(b"one\r\ntwo").await.unwrap();
        drop(tx);
        assert_eq!(
            reader.read_line_cancel_safe().await.unwrap().unwrap(),
            "one"
        );
        assert_eq!(
            reader.read_line_cancel_safe().await.unwrap().unwrap(),
            "two"
        );
        assert!(reader.read_line_cancel_safe().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn actor_enforces_semaphore_concurrency_cap() {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (actor, join) =
            spawn_bounded_worker_actor(32, 2, Duration::from_millis(25), shutdown_rx);

        let mut futs = Vec::new();
        for i in 0..6u64 {
            let a = actor.clone();
            futs.push(tokio::spawn(async move {
                a.dispatch(
                    RpcRequest {
                        id: i,
                        op: "double".into(),
                        payload: i as i64,
                    },
                    Duration::from_secs(2),
                )
                .await
            }));
        }
        for (i, h) in futs.into_iter().enumerate() {
            let resp = h.await.unwrap().unwrap();
            assert_eq!(resp.value, (i as i64) * 2);
        }
        assert!(actor.max_observed_inflight() <= 2);

        let _ = shutdown_tx.send(true);
        let count = join.await.unwrap();
        assert_eq!(count, 6);
    }

    #[tokio::test]
    async fn actor_try_dispatch_triggers_backpressure_when_full() {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (actor, join) =
            spawn_bounded_worker_actor(1, 1, Duration::from_millis(60), shutdown_rx);

        // Keep worker busy then saturate cap=1 mailbox
        let _r1 = actor
            .try_dispatch(RpcRequest {
                id: 1,
                op: "double".into(),
                payload: 1,
            })
            .unwrap();
        tokio::time::sleep(Duration::from_millis(5)).await;
        let r2 = actor.try_dispatch(RpcRequest {
            id: 2,
            op: "double".into(),
            payload: 2,
        });
        let r3 = actor.try_dispatch(RpcRequest {
            id: 3,
            op: "double".into(),
            payload: 3,
        });
        assert!(r2.is_ok());
        assert!(matches!(r3, Err(ProdAsyncError::MailboxFull)));

        let _ = shutdown_tx.send(true);
        let _ = join.await;
    }

    #[tokio::test]
    async fn actor_stateful_accumulation_never_loses_updates() {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (actor, join) = spawn_bounded_worker_actor(16, 4, Duration::ZERO, shutdown_rx);
        let mut last = 0;
        for i in 1..=10i64 {
            let r = actor
                .dispatch(
                    RpcRequest {
                        id: i as u64,
                        op: "accum".into(),
                        payload: i,
                    },
                    Duration::from_secs(1),
                )
                .await
                .unwrap();
            last = r.value;
        }
        assert_eq!(last, 55);
        let _ = shutdown_tx.send(true);
        let _ = join.await;
    }

    #[tokio::test]
    async fn actor_dispatch_times_out_when_worker_slow() {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (actor, join) =
            spawn_bounded_worker_actor(4, 1, Duration::from_millis(120), shutdown_rx);
        let err = actor
            .dispatch(
                RpcRequest {
                    id: 99,
                    op: "slow_double".into(),
                    payload: 5,
                },
                Duration::from_millis(15),
            )
            .await
            .unwrap_err();
        assert!(matches!(err, ProdAsyncError::TimedOut(_)));
        let _ = shutdown_tx.send(true);
        let _ = join.await;
    }

    #[tokio::test]
    async fn actor_drains_queued_jobs_on_shutdown() {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (actor, join) =
            spawn_bounded_worker_actor(8, 2, Duration::from_millis(10), shutdown_rx);
        let rx1 = actor
            .try_dispatch(RpcRequest {
                id: 1,
                op: "double".into(),
                payload: 12,
            })
            .unwrap();
        let rx2 = actor
            .try_dispatch(RpcRequest {
                id: 2,
                op: "double".into(),
                payload: 15,
            })
            .unwrap();
        let _ = shutdown_tx.send(true);
        assert_eq!(rx1.await.unwrap().value, 24);
        assert_eq!(rx2.await.unwrap().value, 30);
        let done = join.await.unwrap();
        assert_eq!(done, 2);
    }

    #[tokio::test]
    async fn loopback_tcp_server_single_rpc() {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (actor, actor_join) =
            spawn_bounded_worker_actor(16, 4, Duration::ZERO, shutdown_rx.clone());
        let (addr, server_join) = start_tcp_server(actor, shutdown_rx).await.unwrap();

        let resp = send_tcp_rpc(
            addr,
            &RpcRequest {
                id: 7,
                op: "double".into(),
                payload: 42,
            },
            Duration::from_secs(2),
        )
        .await
        .unwrap();
        assert!(resp.ok);
        assert_eq!(resp.id, 7);
        assert_eq!(resp.value, 84);

        let _ = shutdown_tx.send(true);
        let _ = server_join.await;
        let _ = actor_join.await;
    }

    #[tokio::test]
    async fn loopback_tcp_server_handles_concurrent_clients() {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (actor, actor_join) =
            spawn_bounded_worker_actor(32, 4, Duration::from_millis(2), shutdown_rx.clone());
        let (addr, server_join) = start_tcp_server(actor, shutdown_rx).await.unwrap();

        let mut clients = Vec::new();
        for i in 1..=12u64 {
            clients.push(tokio::spawn(async move {
                send_tcp_rpc(
                    addr,
                    &RpcRequest {
                        id: i,
                        op: "double".into(),
                        payload: i as i64,
                    },
                    Duration::from_secs(2),
                )
                .await
            }));
        }
        for (idx, h) in clients.into_iter().enumerate() {
            let resp = h.await.unwrap().unwrap();
            assert_eq!(resp.value, ((idx + 1) as i64) * 2);
        }

        let _ = shutdown_tx.send(true);
        let _ = server_join.await;
        let _ = actor_join.await;
    }

    #[tokio::test]
    async fn tcp_client_rejects_corrupt_json_gracefully() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut s, _) = listener.accept().await.unwrap();
            let _ = read_frame(&mut s).await;
            let _ = write_frame(&mut s, b"{not valid json}").await;
        });

        let err = send_tcp_rpc(
            addr,
            &RpcRequest {
                id: 1,
                op: "double".into(),
                payload: 1,
            },
            Duration::from_secs(1),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, ProdAsyncError::Json(_)));
    }

    #[tokio::test]
    async fn tcp_client_handles_immediate_server_eof() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (s, _) = listener.accept().await.unwrap();
            drop(s);
        });
        let err = send_tcp_rpc(
            addr,
            &RpcRequest {
                id: 1,
                op: "double".into(),
                payload: 1,
            },
            Duration::from_secs(1),
        )
        .await
        .unwrap_err();
        assert!(matches!(
            err,
            ProdAsyncError::ChannelClosed | ProdAsyncError::Io(_)
        ));
    }

    #[tokio::test]
    async fn multiple_frames_over_single_persistent_tcp_connection() {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (actor, actor_join) =
            spawn_bounded_worker_actor(8, 2, Duration::ZERO, shutdown_rx.clone());
        let (addr, server_join) = start_tcp_server(actor, shutdown_rx).await.unwrap();

        let mut stream = TcpStream::connect(addr).await.unwrap();
        for id in 1..=5u64 {
            let req = RpcRequest {
                id,
                op: "inc".into(),
                payload: id as i64 * 10,
            };
            write_frame(&mut stream, &serde_json::to_vec(&req).unwrap())
                .await
                .unwrap();
            let raw = read_frame(&mut stream).await.unwrap().unwrap();
            let resp: RpcResponse = serde_json::from_slice(&raw).unwrap();
            assert_eq!(resp.id, id);
            assert_eq!(resp.value, id as i64 * 10 + 1);
        }
        drop(stream);

        let _ = shutdown_tx.send(true);
        let _ = server_join.await;
        let _ = actor_join.await;
    }

    #[tokio::test]
    async fn pinning_unpin_future_allows_reuse_across_select() {
        let (tx1, mut rx1) = mpsc::channel::<u32>(4);
        let (tx2, mut rx2) = mpsc::channel::<u32>(4);
        tx1.send(10).await.unwrap();
        tx2.send(20).await.unwrap();

        let timer = tokio::time::sleep(Duration::from_millis(80));
        tokio::pin!(timer);
        let mut got = Vec::new();
        for _ in 0..2 {
            tokio::select! {
                Some(v) = rx1.recv() => got.push(v),
                Some(v) = rx2.recv() => got.push(v),
                _ = &mut timer => panic!("should receive both before timer"),
            }
        }
        got.sort_unstable();
        assert_eq!(got, vec![10, 20]);
    }

    #[tokio::test]
    async fn dispatch_returns_closed_after_shutdown_completes() {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (actor, join) = spawn_bounded_worker_actor(4, 1, Duration::ZERO, shutdown_rx);
        let _ = shutdown_tx.send(true);
        let _ = join.await;
        let err = actor
            .dispatch(
                RpcRequest {
                    id: 1,
                    op: "double".into(),
                    payload: 3,
                },
                Duration::from_millis(50),
            )
            .await
            .unwrap_err();
        assert!(matches!(err, ProdAsyncError::ChannelClosed));
    }

    #[tokio::test]
    async fn empty_frame_roundtrip_succeeds() {
        let (mut a, mut b) = duplex(64);
        write_frame(&mut a, b"").await.unwrap();
        let got = read_frame(&mut b).await.unwrap().unwrap();
        assert!(got.is_empty());
    }

    #[tokio::test]
    async fn rpc_client_timeout_when_server_never_replies() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (done_tx, done_rx) = oneshot::channel::<()>();
        tokio::spawn(async move {
            let (_s, _) = listener.accept().await.unwrap();
            let _ = done_rx.await;
        });

        let err = send_tcp_rpc(
            addr,
            &RpcRequest {
                id: 1,
                op: "double".into(),
                payload: 1,
            },
            Duration::from_millis(25),
        )
        .await
        .unwrap_err();
        let _ = done_tx.send(());
        assert!(matches!(err, ProdAsyncError::TimedOut(_)));
    }

    #[tokio::test]
    async fn zero_concurrency_clamps_safely_to_one() {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (actor, join) = spawn_bounded_worker_actor(0, 0, Duration::ZERO, shutdown_rx);
        let resp = actor
            .dispatch(
                RpcRequest {
                    id: 1,
                    op: "double".into(),
                    payload: 9,
                },
                Duration::from_secs(1),
            )
            .await
            .unwrap();
        assert_eq!(resp.value, 18);
        let _ = shutdown_tx.send(true);
        let _ = join.await;
    }

    #[tokio::test]
    async fn slow_client_timeout_on_server_side() {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (actor, actor_join) =
            spawn_bounded_worker_actor(4, 1, Duration::from_millis(80), shutdown_rx);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let srv = tokio::spawn(async move {
            let (s, _) = listener.accept().await.unwrap();
            handle_tcp_conn(s, actor, Duration::from_millis(15)).await
        });

        let mut client = TcpStream::connect(addr).await.unwrap();
        let req = RpcRequest {
            id: 1,
            op: "double".into(),
            payload: 2,
        };
        write_frame(&mut client, &serde_json::to_vec(&req).unwrap())
            .await
            .unwrap();
        let srv_res = srv.await.unwrap();
        assert!(matches!(srv_res, Err(ProdAsyncError::TimedOut(_))));

        let _ = shutdown_tx.send(true);
        let _ = actor_join.await;
    }

    #[tokio::test]
    async fn zero_mailbox_capacity_clamps_safely_and_processes_job() {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (actor, join) = spawn_bounded_worker_actor(0, 2, Duration::ZERO, shutdown_rx);
        let resp = actor
            .dispatch(
                RpcRequest {
                    id: 11,
                    op: "double".into(),
                    payload: 33,
                },
                Duration::from_secs(1),
            )
            .await
            .unwrap();
        assert_eq!(resp.value, 66);
        let _ = shutdown_tx.send(true);
        assert_eq!(join.await.unwrap(), 1);
    }

    #[tokio::test]
    async fn select_timeout_cancellation_keeps_actor_healthy_for_subsequent_calls() {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (actor, join) =
            spawn_bounded_worker_actor(8, 2, Duration::from_millis(60), shutdown_rx);

        let timed_out = actor
            .dispatch(
                RpcRequest {
                    id: 101,
                    op: "slow_double".into(),
                    payload: 10,
                },
                Duration::from_millis(10),
            )
            .await
            .unwrap_err();
        assert!(matches!(timed_out, ProdAsyncError::TimedOut(_)));

        let ok_next = actor
            .dispatch(
                RpcRequest {
                    id: 102,
                    op: "double".into(),
                    payload: 10,
                },
                Duration::from_secs(1),
            )
            .await
            .unwrap();
        assert_eq!(ok_next.value, 20);

        let _ = shutdown_tx.send(true);
        let _ = join.await;
    }
}
