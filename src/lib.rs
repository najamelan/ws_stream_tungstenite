#![ cfg_attr( nightly, feature(doc_cfg)                                                ) ]
#![ doc = include_str!( "../README.md" )                                                 ]
#![ doc     ( html_root_url = "https://docs.rs/ws_stream_tungstenite"                  ) ]
#![ deny    ( missing_docs                                                             ) ]
#![ forbid  ( unsafe_code                                                              ) ]
#![ allow   ( clippy::suspicious_else_formatting, clippy::too_long_first_doc_paragraph ) ]

#![ warn
(
	missing_debug_implementations ,
	missing_docs                  ,
	nonstandard_style             ,
	rust_2018_idioms              ,
	trivial_casts                 ,
	trivial_numeric_casts         ,
	unused_extern_crates          ,
	unused_qualifications         ,
	single_use_lifetimes          ,
	unreachable_pub               ,
	variant_size_differences      ,
)]

           mod ws_stream      ;
           mod ws_event       ;
           mod ws_err         ;
pub(crate) mod tung_websocket ;

pub use
{
	self::ws_err    :: WsErr    ,
	self::ws_event  :: WsEvent  ,
	self::ws_stream :: WsStream ,
};



mod import
{
	pub(crate) use
	{
		async_io_stream   :: { IoStream                                                    } ,
		async_tungstenite :: { WebSocketStream as ATungSocket                              } ,
		bitflags          :: { bitflags                                                    } ,
		futures_core      :: { ready, Stream                                               } ,
		futures_io        :: { AsyncBufRead, AsyncRead, AsyncWrite                         } ,
		futures_sink      :: { Sink                                                        } ,
		futures_util      :: { FutureExt                                                   } ,
		pharos            :: { Observable, Observe, ObserveConfig, PharErr, Pharos         } ,
		std               :: { collections::VecDeque, fmt, io, io::{ IoSlice, IoSliceMut } } ,
		std               :: { pin::Pin, sync::Arc, task::{ Context, Poll }                } ,
		tracing           :: { error                                                       } ,

		tungstenite::
		{
			protocol :: { frame::coding::CloseCode, CloseFrame } ,
			Bytes                                                ,
			Error   as TungErr                                   ,
			Message as TungMessage                               ,
			Utf8Bytes                                            ,
		},
	};


	#[ cfg( feature = "tokio" ) ]
	//
	pub(crate) use tokio::io::{ AsyncRead as TokAsyncRead, AsyncWrite as TokAsyncWrite };



	#[ cfg( test ) ]
	//
	pub(crate) use
	{
		assert_matches        :: { assert_matches                                       } ,
		futures               :: { executor::block_on, future::join, SinkExt, StreamExt } ,
		futures_ringbuf       :: { Endpoint                                             } ,
		futures_test::task    :: { noop_waker                                           } ,
		pharos                :: { Channel                                              } ,
		tracing               :: { info, trace                                          } ,
		tungstenite::protocol :: { Role                                                 } ,
	};
}
