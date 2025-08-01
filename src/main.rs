use axum::{
    Router,
    extract::connect_info::{ConnectInfo, Connected},
    routing::get,
    serve::IncomingStream,
};
use libc::{getsockopt, socklen_t, tcp_info};
use std::ffi::c_void;
use std::os::fd::AsRawFd;
use tokio::net::TcpListener;

#[derive(Clone, Debug)]
struct MyConnectInfo {
    snd_mss: u32,
    pmtu: u32,
    options: u8,
}

fn new_tcp_info() -> tcp_info {
    tcp_info {
        tcpi_state: 0,
        tcpi_ca_state: 0,
        tcpi_retransmits: 0,
        tcpi_probes: 0,
        tcpi_backoff: 0,
        tcpi_options: 0,
        tcpi_snd_rcv_wscale: 0,
        tcpi_rto: 0,
        tcpi_ato: 0,
        tcpi_snd_mss: 0,
        tcpi_rcv_mss: 0,
        tcpi_unacked: 0,
        tcpi_sacked: 0,
        tcpi_lost: 0,
        tcpi_retrans: 0,
        tcpi_fackets: 0,
        tcpi_last_data_sent: 0,
        tcpi_last_ack_sent: 0,
        tcpi_last_data_recv: 0,
        tcpi_last_ack_recv: 0,
        tcpi_pmtu: 0,
        tcpi_rcv_ssthresh: 0,
        tcpi_rtt: 0,
        tcpi_rttvar: 0,
        tcpi_snd_ssthresh: 0,
        tcpi_snd_cwnd: 0,
        tcpi_advmss: 0,
        tcpi_reordering: 0,
        tcpi_rcv_rtt: 0,
        tcpi_rcv_space: 0,
        tcpi_total_retrans: 0,
    }
}

impl Connected<IncomingStream<'_, TcpListener>> for MyConnectInfo {
    fn connect_info(target: IncomingStream<'_, TcpListener>) -> Self {
        let s = target.io().as_raw_fd();
        const PROTO_TCP: i32 = 6;
        const TCP_INFO: i32 = 11;
        let mut info = new_tcp_info();
        let mut info_sz: socklen_t = size_of::<tcp_info>() as socklen_t;
        unsafe {
            let r = getsockopt(
                s,
                PROTO_TCP,
                TCP_INFO,
                &raw mut info as *mut c_void,
                &raw mut info_sz,
            );
            println!("getsockopt returned {r}");
        }
        MyConnectInfo {
            snd_mss: info.tcpi_snd_mss,
            pmtu: info.tcpi_pmtu,
            options: info.tcpi_options,
        }
    }
}

#[tokio::main]
async fn main() {
    println!("Hello, world!");
    let app = Router::new().route("/", get(handler));

    async fn handler(ConnectInfo(my_connect_info): ConnectInfo<MyConnectInfo>) -> String {
        let mss = my_connect_info.snd_mss;
        let pmtu = my_connect_info.pmtu;
        let options = my_connect_info.options;
        let timestamp_str = match options & 1 {
            0 => "disabled",
            1 => "enabled",
            _ => "unknown",
        };
        let type_str = match mss {
            /* ipv4 = 1500 - 20 (ipv4) - 20 (tcp) = 1460 */
            1460 => "ipv4 without VPN",
            /* ipv4 = 1500 - 20 (ipv4) - 20 (tcp) - 8 (pppoe)  = 1452 */
            1452 => "ipv4 with PPPoE-based uplink",
            /* ipv4 = 1500 - 20 (ipv4) - 32 (tcp + timestamps 10 byte + 2 byte padding) = 1448 */
            1448 => "ipv4 without VPN and TCP timestamps enabled",
            /* ipv4 = 1500 - 20 (ipv4) - 32 (tcp + timestamps 10 byte + 2 byte padding) - 8 (pppoe) = 1440 */
            1440 => {
                "ipv4 without VPN, TCP timestamps enabled and PPPoE-based uplink or IPv6 without VPN"
            }
            /* ipv6 = 1500 - 40 (ipv6) - 20 (tcp) = 1440 */
            //1440 => "ipv6 without VPN",
            /* ipv6 = 1500 - 40 (ipv6) - 20 (tcp) - 8 (pppoe) = 1432 */
            1432 => "ipv6 without VPN with PPPoE-based uplink",
            /* ipv6 = 1500 - 40 (ipv4) - 32 (tcp + timestamps 10 byte + 2 byte padding) = 1428 */
            1428 => "ipv6 without VPN and TCP timestamps enabled",
            /* ipv6 = 1500 - 40 (ipv4) - 32 (tcp + timestamps 10 byte + 2 byte padding) - 8 (pppoe) = 1420 */
            1420 => "ipv6 without VPN, TCP timestamps enabled and PPPoE-based uplink",
            _ => "some VPN",
        };
        format!(
            "Hello the MSS of packets sent from you is {mss}. You are probably using {type_str}. According to TCP options, timestamps are {timestamp_str}. pmtu is {pmtu}, options is {options}"
        )
    }
    let listener = tokio::net::TcpListener::bind("[::]:3000").await.unwrap();
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<MyConnectInfo>(),
    )
    .await
    .unwrap();
}
