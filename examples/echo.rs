//! This is an echo server that returns all incoming bytes, without framing. It is used for the tests in
//! ws_stream_wasm.
//!
//! It copies with `tokio::io::copy_buf`, not `futures::io::copy_buf`, see `handle_conn` for why. That needs the
//! `tokio_io` feature: `cargo run --example echo --features tokio_io`.
//
use
{
	async_tungstenite     :: { accept_async, tokio::TokioAdapter } ,
	std                   :: { env, io, net::SocketAddr          } ,
	tokio::io             :: { copy_buf, split, BufReader        } ,
	tokio::net            :: { TcpListener, TcpStream            } ,
	tracing               :: { *                                 } ,
	ws_stream_tungstenite :: { *                                 } ,
};



#[ tokio::main ]
//
async fn main()
{
	// flexi_logger::Logger::with_str( "echo=trace, ws_stream_tungstenite=debug, tungstenite=warn, tokio_tungstenite=warn, tokio=warn" ).start().unwrap();
	let addr: SocketAddr = env::args()

		.nth(1)
		.unwrap_or_else( || "127.0.0.1:3212".to_string() )
		.parse()
		.unwrap();


	println!( "server task listening at: {}", addr );

	let socket = TcpListener::bind( &addr ).await.unwrap();

	loop
	{
		tokio::spawn( handle_conn(socket.accept().await) );
	}
}



async fn handle_conn( stream: Result<(TcpStream, SocketAddr), io::Error> )
{
	// If the TCP stream fails, we stop processing this connection
	//
	let (tcp_stream, peer_addr) = match stream
	{
		Ok( tuple ) => tuple,

		Err(e) =>
		{
			debug!( "Failed TCP incoming connection: {}", e );
			return;
		}
	};


	let s = accept_async( TokioAdapter::new(tcp_stream) ).await;


	// If the Ws handshake fails, we stop processing this connection
	//
	let socket = match s
	{
		Ok(ws) => ws,

		Err(e) =>
		{
			debug!( "Failed WebSocket HandShake: {}", e );
			return;
		}
	};


	info!( "Incoming connection from: {}", peer_addr );
	let ws_stream            = WsStream::new( socket );
	let (reader, mut writer) = split( ws_stream );

	// Use tokio's copy_buf, not the one from futures: that one deadlocks here now and then.
	//
	// WsStream can't always send what it's given right away. tungstenite keeps the websocket frames in a buffer
	// until it's flushed, and when the TCP send buffer is full, a flush has to wait. WsStream tries to flush after
	// each write, but it can't wait for that: it has to report the bytes as written. So data can stay in the buffer
	// until someone calls flush.
	//
	// futures::io::copy_buf only flushes when the reader reaches the end, which for an echo means when the client
	// closes the connection. The client waits for the whole echo before it does that, while copy_buf waits for the
	// client to send more before it writes or flushes again. Neither side moves, and the end of the echo stays in
	// the buffer. It depends on whether the last flush found the TCP send buffer full, so it hangs only sometimes.
	// It made a test of ws_stream_wasm with a 4MB message fail now and then in CI. A native client that sends 4MB
	// with a small receive buffer got stuck in about half of the runs.
	//
	// tokio::io::copy_buf flushes whenever the reader has nothing ready, so whatever was written gets sent. It does
	// since tokio 1.54 (tokio::io::copy since 1.10). Cargo.lock isn't committed, so a build resolves to a recent
	// tokio, but an older one would deadlock like futures' copy_buf.
	//
	// The BufReader allows our AsyncRead to work with a bigger buffer than the default 8k. This improves
	// performance quite a bit.
	//
	if let Err(e) = copy_buf( &mut BufReader::with_capacity(64_000, reader), &mut writer ).await
	{
		error!( "{:?}", e.kind() )
	}
}
