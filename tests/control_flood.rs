// A remote sending many messages that don't produce data, like pings, must not be able to crash or starve us:
//
// ✔ many pings waiting at once don't overflow the stack (this used to abort the process).
// ✔ after a number of them, poll_read yields: it returns pending and wakes up the task right away.
//
use
{
	async_tungstenite     :: { WebSocketStream                             } ,
	futures               :: { executor::block_on, AsyncRead, AsyncReadExt } ,
	futures_ringbuf       :: { Endpoint                                    } ,
	futures_test::task    :: { new_count_waker                             } ,
	std                   :: { pin::Pin, task::Context, thread             } ,
	tungstenite           :: { protocol::Role, Message                     } ,
	ws_stream_tungstenite :: { *                                           } ,
};



// Write the messages before the server starts reading, so they are all waiting at once.
//
fn send_pings( cs: Endpoint, n: usize ) -> WebSocketStream<Endpoint>
{
	block_on( async move
	{
		let mut socket = WebSocketStream::from_raw_socket( cs, Role::Client, None ).await;


		for _ in 0..n
		{
			socket.send( Message::Ping(vec![].into()) ).await.expect( "ping" );
		}


		socket.send( Message::binary(vec![7u8]) ).await.expect( "binary" );

		socket
	})
}



#[ test ]
//
fn ping_flood()
{
	const N: usize = 100_000;
	let (sc, cs) = Endpoint::pair( 2_000_000, 2_000_000 );
	let _client  = send_pings( cs, N );


	// The stack size of a tokio worker thread.
	//
	let server = thread::Builder::new()

		.stack_size( 2 * 1024 * 1024 )
		.spawn( move ||
		{
			block_on( async move
			{
				let mut ws  = WsStream::new( WebSocketStream::from_raw_socket(sc, Role::Server, None).await );
				let mut buf = [0u8; 8];
				let     n   = ws.read( &mut buf ).await.expect( "read" );

				assert_eq!( &buf[..n], &[7] );
			})
		})
		.expect( "spawn server thread" );


	server.join().expect( "server" );
}



#[ test ]
//
fn ping_flood_yields()
{
	let (sc, cs) = Endpoint::pair( 100_000, 100_000 );
	let _client  = send_pings( cs, 1_000 );

	let mut ws = block_on( async
	{
		WsStream::new( WebSocketStream::from_raw_socket(sc, Role::Server, None).await )
	});

	let     (waker, count) = new_count_waker();
	let mut cx             = Context::from_waker( &waker );
	let mut buf            = [0u8; 8];

	assert!( Pin::new(&mut ws).poll_read(&mut cx, &mut buf).is_pending() );

	assert_eq!( count.get(), 1 );

	// Eventually we get the data.
	//
	let n = block_on( ws.read(&mut buf) ).expect( "read" );

	assert_eq!( &buf[..n], &[7] );
}
