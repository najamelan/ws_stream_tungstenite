// As the client, the stream only ends when the server closes the connection. Writing between receiving the close
// frame of the server and the end of the stream returns NotConnected:
//
// ✔ write after the remote closed, before the stream ended.
//
use
{
	async_tungstenite     :: { WebSocketStream                              } ,
	futures               :: { executor::block_on, AsyncRead, AsyncWriteExt } ,
	futures_ringbuf       :: { Endpoint                                     } ,
	futures_test::task    :: { noop_waker                                   } ,
	std                   :: { io, pin::Pin, task::Context                  } ,
	tungstenite::protocol :: { Role                                         } ,
	ws_stream_tungstenite :: { *                                            } ,
};



#[ test ]
//
fn write_after_remote_close()
{
	let (sc, cs) = Endpoint::pair( 10_000, 10_000 );

	// The remote server sends its close frame and keeps the connection open.
	//
	let mut server = block_on( async
	{
		WebSocketStream::from_raw_socket( cs, Role::Server, None ).await
	});

	block_on( server.close(None) ).expect( "close server" );

	let mut ws = block_on( async
	{
		WsStream::new( WebSocketStream::from_raw_socket(sc, Role::Client, None).await )
	});

	let     w   = noop_waker();
	let mut cx  = Context::from_waker( &w );
	let mut buf = [0u8; 8];

	// Reads the close frame and answers it. The stream doesn't end, since the server keeps the connection.
	//
	assert!( Pin::new(&mut ws).poll_read(&mut cx, &mut buf).is_pending() );

	let err = block_on( ws.write(&[1]) ).expect_err( "write after the remote closed" );

	assert_eq!( err.kind(), io::ErrorKind::NotConnected );
}
