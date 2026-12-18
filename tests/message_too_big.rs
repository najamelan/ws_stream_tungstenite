// When the remote sends a frame bigger than max_frame_size:
//
// ✔ the remote receives close code 1009 (message too big).
// ✔ reading ends, and the error is reported as an event.
//
use
{
	assert_matches        :: { assert_matches                                                         } ,
	async_tungstenite     :: { WebSocketStream                                                        } ,
	futures               :: { executor::block_on, future::join, AsyncReadExt, StreamExt              } ,
	futures_ringbuf       :: { Endpoint                                                               } ,
	pharos                :: { Observable, ObserveConfig                                              } ,
	tungstenite           :: { protocol::{ frame::coding::CloseCode, Role, WebSocketConfig }, Message } ,
	ws_stream_tungstenite :: { *                                                                      } ,
};



#[ test ]
//
fn message_too_big()
{
	let (sc, cs) = Endpoint::pair( 10_000, 10_000 );


	let server = async
	{
		let mut conf = WebSocketConfig::default();

		conf.max_frame_size = Some(10);

		let mut ws     = WsStream::new( WebSocketStream::from_raw_socket(sc, Role::Server, Some(conf)).await );
		let mut events = ws.observe( ObserveConfig::default() ).expect( "observe" );
		let mut rest   = Vec::new();

		ws.read_to_end( &mut rest ).await.expect( "read to end" );

		assert!( rest.is_empty() );

		drop(ws);

		match events.next().await.expect( "an event" )
		{
			WsEvent::Error(e) => assert_matches!( *e, WsErr::Tungstenite { source: tungstenite::Error::Capacity(_) } ) ,
			evt               => panic!( "unexpected event: {evt:?}" )                                                 ,
		}
	};


	let client = async
	{
		let mut socket = WebSocketStream::from_raw_socket( cs, Role::Client, None ).await;

		socket.send( Message::binary(vec![1u8; 100]) ).await.expect( "send" );

		match socket.next().await
		{
			Some( Ok( Message::Close( Some(frame) ) ) ) => assert_eq!( frame.code, CloseCode::Size ) ,
			other => panic!( "expected a close frame, got: {other:?}" )                              ,
		}
	};


	block_on( join(server, client) );
}
