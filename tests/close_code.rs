// Verify the close frame that `close` sends:
//
// ✔ when we close first, the remote receives close code 1000 (normal closure).
// ✔ when the remote closed first, tungstenite echoes its close code and close doesn't send a second frame.
// ✔ when we already sent a close frame because the remote sent a text message, close doesn't send a second frame.
//
use
{
	async_tungstenite     :: { WebSocketStream                                                                  } ,
	futures               :: { executor::block_on, future::join, AsyncReadExt, AsyncWriteExt, Future, StreamExt } ,
	futures_ringbuf       :: { Endpoint                                                                         } ,
	std                   :: { sync::mpsc, thread, time::Duration                                               } ,
	tungstenite           :: { protocol::{ frame::coding::CloseCode, CloseFrame, Role }, Message                } ,
	ws_stream_tungstenite :: { *                                                                                } ,
};



// Fail instead of hanging forever if the close handshake doesn't finish.
//
fn with_timeout( test: impl Future<Output = ()> + Send + 'static )
{
	let (tx, rx) = mpsc::channel();


	let handle = thread::spawn( move ||
	{
		block_on( test );

		let _ = tx.send(());
	});


	match rx.recv_timeout( Duration::from_secs(30) )
	{
		Ok(()) => handle.join().expect( "test thread" ),

		Err(_) => match handle.join()
		{
			// The test panicked, show the panic of the test.
			//
			Err(e) => std::panic::resume_unwind(e)               ,
			Ok(_)  => panic!( "the test didn't finish in time" ) ,
		}
	}
}



// Reads until the end of the stream, to drive the close handshake.
//
async fn drive( ws: &mut WsStream<Endpoint> )
{
	let mut rest = Vec::new();

	ws.read_to_end( &mut rest ).await.expect( "read to end" );

	assert!( rest.is_empty() );
}



#[ test ]
//
fn close_sends_normal()
{
	with_timeout( async
	{
		let (sc, cs) = Endpoint::pair( 1000, 1000 );


		let server = async
		{
			let mut ws = WsStream::new( WebSocketStream::from_raw_socket(sc, Role::Server, None).await );

			ws.close().await.expect( "close" );
			drive( &mut ws ).await;
		};


		let client = async
		{
			let mut socket = WebSocketStream::from_raw_socket( cs, Role::Client, None ).await;
			let     frame  = CloseFrame { code: CloseCode::Normal, reason: "".into() };

			assert_eq!( Some(Message::Close(Some(frame))), socket.next().await.transpose().expect("close") );
			assert!( socket.next().await.is_none() );
		};


		join( server, client ).await;
	});
}



#[ test ]
//
fn close_after_remote_closed()
{
	with_timeout( async
	{
		let (sc, cs) = Endpoint::pair( 1000, 1000 );
		let frame    = CloseFrame { code: CloseCode::Away, reason: "bye".into() };
		let echo     = frame.clone();


		let server = async
		{
			let mut ws = WsStream::new( WebSocketStream::from_raw_socket(sc, Role::Server, None).await );

			drive( &mut ws ).await;
			ws.close().await.expect( "close" );
		};


		let client = async move
		{
			let mut socket = WebSocketStream::from_raw_socket( cs, Role::Client, None ).await;

			socket.close( Some(frame) ).await.expect( "close client" );

			assert_eq!( Some(Message::Close(Some(echo))), socket.next().await.transpose().expect("echo") );
			assert!( socket.next().await.is_none() );
		};


		join( server, client ).await;
	});
}



#[ test ]
//
fn close_after_text()
{
	with_timeout( async
	{
		let (sc, cs) = Endpoint::pair( 1000, 1000 );


		let server = async
		{
			let mut ws = WsStream::new( WebSocketStream::from_raw_socket(sc, Role::Server, None).await );

			drive( &mut ws ).await;
			ws.close().await.expect( "close" );
		};


		let client = async
		{
			let mut socket = WebSocketStream::from_raw_socket( cs, Role::Client, None ).await;
			let     frame  = CloseFrame { code: CloseCode::Unsupported, reason: "Text messages are not supported.".into() };

			socket.send( Message::Text("Hi".into()) ).await.expect( "send text" );

			assert_eq!( Some(Message::Close(Some(frame))), socket.next().await.transpose().expect("close") );
			assert!( socket.next().await.is_none() );
		};


		join( server, client ).await;
	});
}
