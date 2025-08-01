
use axum::{
    extract::connect_info::{ConnectInfo, Connected},
    routing::get,
    serve::IncomingStream,
    Router,
};
use tokio::net::TcpListener;

#[derive(Clone, Debug)]
struct MyConnectInfo {
    rcv_mss: u64,
	snd_mss:  u64
}

impl Connected<IncomingStream<'_, TcpListener>> for MyConnectInfo {
    fn connect_info(target: IncomingStream<'_, TcpListener>) -> Self {
        MyConnectInfo {
            rcv_mss: 1234,
            snd_mss: 5678,
        }
    }
}

#[tokio::main]
async fn main() {
    println!("Hello, world!");
    let app = Router::new().route("/", get(handler));

    async fn handler(
        ConnectInfo(my_connect_info): ConnectInfo<MyConnectInfo>,
    ) -> String {
        format!("Hello {my_connect_info:?}")
    }
	let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
	axum::serve(listener, app.into_make_service_with_connect_info::<MyConnectInfo>()).await.unwrap();
}
