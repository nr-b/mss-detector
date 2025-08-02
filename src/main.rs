use axum::{
    Router,
    extract::connect_info::{ConnectInfo, Connected},
    routing::{post, get},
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
    remote_addr: std::net::SocketAddr,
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
            remote_addr: target.remote_addr().clone(),
        }
    }
}

fn is_ipv6(sockaddr: std::net::SocketAddr) -> bool {
    return match sockaddr.ip() {
        std::net::IpAddr::V4(_) => false,
        std::net::IpAddr::V6(ipv6) => ipv6.to_ipv4_mapped().is_none()
    }
}

#[tokio::main]
async fn main() {
    println!("Hello, world!");
    let app = Router::new().route("/", get(handler))
        .route("/", post(handler));

    async fn handler(ConnectInfo(my_connect_info): ConnectInfo<MyConnectInfo>) -> String {
        let mss = my_connect_info.snd_mss;
        let mut mtu_guess = mss;
        let remote_addr = my_connect_info.remote_addr;
        let options = my_connect_info.options;
        let has_timestamps = (options & 1) != 0;

        if is_ipv6(remote_addr) {
            mtu_guess += 40;
        } else {
            mtu_guess += 20;
        }

        // tcp
        mtu_guess += 20;
        if has_timestamps {
            // timestamp tcp options are 10 bytes, but options need to be a multiple of 32 bit (!),
            // so will add 12 bytes overhead
            mtu_guess += 12;
        }

        let timestamp_str = match has_timestamps {
            true => "enabled",
            false => "disabled",
        };
        let afi_str = match is_ipv6(remote_addr) {
            true => "IPv6",
            false => "legacy IPv4",
        };
        let type_str = match mtu_guess {
            1500 => "a native connection without PPPoE",
            1492 => "a native connection with PPPoE",
            _ => "some VPN",
        };
        format!(
            "Hello the MSS of packets sent from you is {mss}. Since you are connecting over {afi_str} and TCP timestamps are {timestamp_str}, your MTU likely is {mtu_guess}. Hence, you are probably using {type_str}. And btw your remote IP is {remote_addr}."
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
