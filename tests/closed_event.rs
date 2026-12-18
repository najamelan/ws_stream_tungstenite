// After the close handshake, observers receive WsEvent::Closed and writing returns NotConnected, in both roles:
//
// ✔ we are the server, the remote closed first.
// ✔ we are the client, the remote closed first.
//
use
{
	assert_matches        :: { assert_matches                                                           } ,
	async_tungstenite     :: { WebSocketStream                                                          } ,
	futures               :: { executor::block_on, future::join, AsyncReadExt, AsyncWriteExt, StreamExt } ,
	futures_ringbuf       :: { Endpoint                                                                 } ,
	pharos                :: { Observable, ObserveConfig                                                } ,
	tungstenite::protocol :: { Role                                                                     } ,
	ws_stream_tungstenite :: { *                                                                        } ,
};



fn closed_event( role: Role )
{
	let (a, b) = Endpoint::pair( 10_000, 10_000 );


	let other = if role == Role::Server { Role::Client }

	else { Role::Server };


	let ours = async
	{
		let mut ws     = WsStream::new( WebSocketStream::from_raw_socket(a, role, None).await );
		let     events = ws.observe( ObserveConfig::default() ).expect( "observe" );
		let mut rest   = Vec::new();

		ws.read_to_end( &mut rest ).await.expect( "read to end" );

		// Writing after the connection is closed.
		//
		let err = ws.write( &[1] ).await.expect_err( "write after close" );

		assert_eq!( err.kind(), std::io::ErrorKind::NotConnected );

		drop(ws);

		let events: Vec<_> = events.collect().await;

		assert_matches!( events.as_slice(), [WsEvent::CloseFrame( None ), WsEvent::Closed] );
	};


	let theirs = async
	{
		let mut socket = WebSocketStream::from_raw_socket( b, other, None ).await;

		socket.close( None ).await.expect( "close" );

		while socket.next().await.is_some() {}
	};


	block_on( join(ours, theirs) );
}



#[ test ]
//
fn closed_event_server()
{
	closed_event( Role::Server );
}


#[ test ]
//
fn closed_event_client()
{
	closed_event( Role::Client );
}
