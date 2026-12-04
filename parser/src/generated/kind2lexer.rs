// Generated from Kind2.g4 by ANTLR 4.13.2
#![allow(dead_code)]
#![allow(nonstandard_style)]
#![allow(unused_imports)]
#![allow(unused_variables)]
use antlr4rust::atn::ATN;
use antlr4rust::char_stream::CharStream;
use antlr4rust::int_stream::IntStream;
use antlr4rust::tree::ParseTree;
use antlr4rust::lexer::{BaseLexer, Lexer, LexerRecog};
use antlr4rust::atn_deserializer::ATNDeserializer;
use antlr4rust::dfa::DFA;
use antlr4rust::lexer_atn_simulator::{LexerATNSimulator, ILexerATNSimulator};
use antlr4rust::PredictionContextCache;
use antlr4rust::recognizer::{Recognizer,Actions};
use antlr4rust::error_listener::ErrorListener;
use antlr4rust::TokenSource;
use antlr4rust::token_factory::{TokenFactory,CommonTokenFactory,TokenAware};
use antlr4rust::token::*;
use antlr4rust::rule_context::{BaseRuleContext,EmptyCustomRuleContext,EmptyContext};
use antlr4rust::parser_rule_context::{ParserRuleContext,BaseParserRuleContext,cast};
use antlr4rust::vocabulary::{Vocabulary,VocabularyImpl};

use antlr4rust::{lazy_static,Tid,TidAble,TidExt};

use std::sync::Arc;
use std::cell::RefCell;
use std::rc::Rc;
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};


	pub const T__0:i32=1; 
	pub const T__1:i32=2; 
	pub const T__2:i32=3; 
	pub const T__3:i32=4; 
	pub const T__4:i32=5; 
	pub const T__5:i32=6; 
	pub const T__6:i32=7; 
	pub const T__7:i32=8; 
	pub const T__8:i32=9; 
	pub const T__9:i32=10; 
	pub const T__10:i32=11; 
	pub const T__11:i32=12; 
	pub const T__12:i32=13; 
	pub const T__13:i32=14; 
	pub const T__14:i32=15; 
	pub const T__15:i32=16; 
	pub const T__16:i32=17; 
	pub const T__17:i32=18; 
	pub const T__18:i32=19; 
	pub const T__19:i32=20; 
	pub const T__20:i32=21; 
	pub const T__21:i32=22; 
	pub const T__22:i32=23; 
	pub const T__23:i32=24; 
	pub const T__24:i32=25; 
	pub const T__25:i32=26; 
	pub const T__26:i32=27; 
	pub const T__27:i32=28; 
	pub const T__28:i32=29; 
	pub const T__29:i32=30; 
	pub const T__30:i32=31; 
	pub const T__31:i32=32; 
	pub const T__32:i32=33; 
	pub const T__33:i32=34; 
	pub const T__34:i32=35; 
	pub const T__35:i32=36; 
	pub const PROPERTY:i32=37; 
	pub const SL_COMMENT:i32=38; 
	pub const BOOL:i32=39; 
	pub const IDENT:i32=40; 
	pub const REAL:i32=41; 
	pub const INT:i32=42; 
	pub const ML_COMMENT:i32=43; 
	pub const WS:i32=44;
	pub const channelNames: [&'static str;0+2] = [
		"DEFAULT_TOKEN_CHANNEL", "HIDDEN"
	];

	pub const modeNames: [&'static str;1] = [
		"DEFAULT_MODE"
	];

	pub const ruleNames: [&'static str;45] = [
		"T__0", "T__1", "T__2", "T__3", "T__4", "T__5", "T__6", "T__7", "T__8", 
		"T__9", "T__10", "T__11", "T__12", "T__13", "T__14", "T__15", "T__16", 
		"T__17", "T__18", "T__19", "T__20", "T__21", "T__22", "T__23", "T__24", 
		"T__25", "T__26", "T__27", "T__28", "T__29", "T__30", "T__31", "T__32", 
		"T__33", "T__34", "T__35", "PROPERTY", "SL_COMMENT", "BOOL", "IDENT", 
		"REAL", "INT", "ML_COMMENT", "WS", "EXPONENT"
	];


	pub const _LITERAL_NAMES: [Option<&'static str>;38] = [
		None, Some("'check'"), Some("';'"), Some("'node'"), Some("'('"), Some("')'"), 
		Some("'returns'"), Some("'let'"), Some("'tel'"), Some("','"), Some("':'"), 
		Some("'var'"), Some("'bool'"), Some("'int'"), Some("'real'"), Some("'='"), 
		Some("'-'"), Some("'pre'"), Some("'*'"), Some("'/'"), Some("'div'"), Some("'mod'"), 
		Some("'+'"), Some("'not'"), Some("'<>'"), Some("'<'"), Some("'<='"), Some("'>'"), 
		Some("'>='"), Some("'and'"), Some("'or'"), Some("'xor'"), Some("'=>'"), 
		Some("'->'"), Some("'if'"), Some("'then'"), Some("'else'"), Some("'--%PROPERTY'")
	];
	pub const _SYMBOLIC_NAMES: [Option<&'static str>;45]  = [
		None, None, None, None, None, None, None, None, None, None, None, None, 
		None, None, None, None, None, None, None, None, None, None, None, None, 
		None, None, None, None, None, None, None, None, None, None, None, None, 
		None, Some("PROPERTY"), Some("SL_COMMENT"), Some("BOOL"), Some("IDENT"), 
		Some("REAL"), Some("INT"), Some("ML_COMMENT"), Some("WS")
	];
	lazy_static!{
	    static ref _shared_context_cache: Arc<PredictionContextCache> = Arc::new(PredictionContextCache::new());
		static ref VOCABULARY: Box<dyn Vocabulary> = Box::new(VocabularyImpl::new(_LITERAL_NAMES.iter(), _SYMBOLIC_NAMES.iter(), None));
	}


pub type LexerContext<'input> = BaseRuleContext<'input,EmptyCustomRuleContext<'input,LocalTokenFactory<'input> >>;
pub type LocalTokenFactory<'input> = CommonTokenFactory;

type From<'a> = <LocalTokenFactory<'a> as TokenFactory<'a> >::From;

pub struct Kind2Lexer<'input, Input:CharStream<From<'input> >> {
	base: BaseLexer<'input,Kind2LexerActions,Input,LocalTokenFactory<'input>>,
}

antlr4rust::tid! { impl<'input,Input> TidAble<'input> for Kind2Lexer<'input,Input> where Input:CharStream<From<'input> > }

impl<'input, Input:CharStream<From<'input> >> Deref for Kind2Lexer<'input,Input>{
	type Target = BaseLexer<'input,Kind2LexerActions,Input,LocalTokenFactory<'input>>;

	fn deref(&self) -> &Self::Target {
		&self.base
	}
}

impl<'input, Input:CharStream<From<'input> >> DerefMut for Kind2Lexer<'input,Input>{
	fn deref_mut(&mut self) -> &mut Self::Target {
		&mut self.base
	}
}


impl<'input, Input:CharStream<From<'input> >> Kind2Lexer<'input,Input>{
    fn get_rule_names(&self) -> &'static [&'static str] {
        &ruleNames
    }
    fn get_literal_names(&self) -> &[Option<&str>] {
        &_LITERAL_NAMES
    }

    fn get_symbolic_names(&self) -> &[Option<&str>] {
        &_SYMBOLIC_NAMES
    }

    fn get_grammar_file_name(&self) -> &'static str {
        "Kind2Lexer.g4"
    }

	pub fn new_with_token_factory(input: Input, tf: &'input LocalTokenFactory<'input>) -> Self {
    	Self {
			base: BaseLexer::new_base_lexer(
				input,
				LexerATNSimulator::new_lexer_atnsimulator(
					_ATN.clone(),
					_decision_to_DFA.clone(),
					_shared_context_cache.clone(),
				),
				Kind2LexerActions{},
				tf
			)
	    }
	}
}

impl<'input, Input:CharStream<From<'input> >> Kind2Lexer<'input,Input> where &'input LocalTokenFactory<'input>:Default{
	pub fn new(input: Input) -> Self{
		Kind2Lexer::new_with_token_factory(input, <&LocalTokenFactory<'input> as Default>::default())
	}
}

pub struct Kind2LexerActions {
}

impl Kind2LexerActions{
}

impl<'input, Input:CharStream<From<'input> >> Actions<'input,BaseLexer<'input,Kind2LexerActions,Input,LocalTokenFactory<'input>>> for Kind2LexerActions{
	}

	impl<'input, Input:CharStream<From<'input> >> Kind2Lexer<'input,Input>{

}

impl<'input, Input:CharStream<From<'input> >> LexerRecog<'input,BaseLexer<'input,Kind2LexerActions,Input,LocalTokenFactory<'input>>> for Kind2LexerActions{
}
impl<'input> TokenAware<'input> for Kind2LexerActions{
	type TF = LocalTokenFactory<'input>;
}

impl<'input, Input:CharStream<From<'input> >> TokenSource<'input> for Kind2Lexer<'input,Input>{
	type TF = LocalTokenFactory<'input>;

    fn next_token(&mut self) -> <Self::TF as TokenFactory<'input>>::Tok {
        self.base.next_token()
    }

    fn get_line(&self) -> isize {
        self.base.get_line()
    }

    fn get_char_position_in_line(&self) -> isize {
        self.base.get_char_position_in_line()
    }

    fn get_input_stream(&mut self) -> Option<&mut dyn IntStream> {
        self.base.get_input_stream()
    }

	fn get_source_name(&self) -> String {
		self.base.get_source_name()
	}

    fn get_token_factory(&self) -> &'input Self::TF {
        self.base.get_token_factory()
    }

    fn get_dfa_string(&self) -> String {
        self.base.get_dfa_string()
    }
}


		lazy_static!{
	    static ref _ATN: Arc<ATN> =
	        Arc::new(ATNDeserializer::new(None).deserialize(&mut _serializedATN.iter()));
	    static ref _decision_to_DFA: Arc<Vec<antlr4rust::RwLock<DFA>>> = {
	        let mut dfa = Vec::new();
	        let size = _ATN.decision_to_state.len() as i32;
	        for i in 0..size {
	            dfa.push(DFA::new(
	                _ATN.clone(),
	                _ATN.get_decision_state(i),
	                i,
	            ).into())
	        }
	        Arc::new(dfa)
	    };
		static ref _serializedATN: Vec<i32> = vec![
			4, 0, 44, 329, 6, -1, 2, 0, 7, 0, 2, 1, 7, 1, 2, 2, 7, 2, 2, 3, 7, 3, 
			2, 4, 7, 4, 2, 5, 7, 5, 2, 6, 7, 6, 2, 7, 7, 7, 2, 8, 7, 8, 2, 9, 7, 
			9, 2, 10, 7, 10, 2, 11, 7, 11, 2, 12, 7, 12, 2, 13, 7, 13, 2, 14, 7, 
			14, 2, 15, 7, 15, 2, 16, 7, 16, 2, 17, 7, 17, 2, 18, 7, 18, 2, 19, 7, 
			19, 2, 20, 7, 20, 2, 21, 7, 21, 2, 22, 7, 22, 2, 23, 7, 23, 2, 24, 7, 
			24, 2, 25, 7, 25, 2, 26, 7, 26, 2, 27, 7, 27, 2, 28, 7, 28, 2, 29, 7, 
			29, 2, 30, 7, 30, 2, 31, 7, 31, 2, 32, 7, 32, 2, 33, 7, 33, 2, 34, 7, 
			34, 2, 35, 7, 35, 2, 36, 7, 36, 2, 37, 7, 37, 2, 38, 7, 38, 2, 39, 7, 
			39, 2, 40, 7, 40, 2, 41, 7, 41, 2, 42, 7, 42, 2, 43, 7, 43, 2, 44, 7, 
			44, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 1, 1, 1, 1, 2, 1, 2, 1, 2, 
			1, 2, 1, 2, 1, 3, 1, 3, 1, 4, 1, 4, 1, 5, 1, 5, 1, 5, 1, 5, 1, 5, 1, 
			5, 1, 5, 1, 5, 1, 6, 1, 6, 1, 6, 1, 6, 1, 7, 1, 7, 1, 7, 1, 7, 1, 8, 
			1, 8, 1, 9, 1, 9, 1, 10, 1, 10, 1, 10, 1, 10, 1, 11, 1, 11, 1, 11, 1, 
			11, 1, 11, 1, 12, 1, 12, 1, 12, 1, 12, 1, 13, 1, 13, 1, 13, 1, 13, 1, 
			13, 1, 14, 1, 14, 1, 15, 1, 15, 1, 16, 1, 16, 1, 16, 1, 16, 1, 17, 1, 
			17, 1, 18, 1, 18, 1, 19, 1, 19, 1, 19, 1, 19, 1, 20, 1, 20, 1, 20, 1, 
			20, 1, 21, 1, 21, 1, 22, 1, 22, 1, 22, 1, 22, 1, 23, 1, 23, 1, 23, 1, 
			24, 1, 24, 1, 25, 1, 25, 1, 25, 1, 26, 1, 26, 1, 27, 1, 27, 1, 27, 1, 
			28, 1, 28, 1, 28, 1, 28, 1, 29, 1, 29, 1, 29, 1, 30, 1, 30, 1, 30, 1, 
			30, 1, 31, 1, 31, 1, 31, 1, 32, 1, 32, 1, 32, 1, 33, 1, 33, 1, 33, 1, 
			34, 1, 34, 1, 34, 1, 34, 1, 34, 1, 35, 1, 35, 1, 35, 1, 35, 1, 35, 1, 
			36, 1, 36, 1, 36, 1, 36, 1, 36, 1, 36, 1, 36, 1, 36, 1, 36, 1, 36, 1, 
			36, 1, 36, 1, 37, 1, 37, 1, 37, 1, 37, 1, 37, 5, 37, 233, 8, 37, 10, 
			37, 12, 37, 236, 9, 37, 3, 37, 238, 8, 37, 1, 37, 1, 37, 1, 38, 1, 38, 
			1, 38, 1, 38, 1, 38, 1, 38, 1, 38, 1, 38, 1, 38, 3, 38, 251, 8, 38, 1, 
			39, 1, 39, 5, 39, 255, 8, 39, 10, 39, 12, 39, 258, 9, 39, 1, 40, 4, 40, 
			261, 8, 40, 11, 40, 12, 40, 262, 1, 40, 1, 40, 5, 40, 267, 8, 40, 10, 
			40, 12, 40, 270, 9, 40, 1, 40, 3, 40, 273, 8, 40, 1, 40, 4, 40, 276, 
			8, 40, 11, 40, 12, 40, 277, 1, 40, 3, 40, 281, 8, 40, 1, 41, 4, 41, 284, 
			8, 41, 11, 41, 12, 41, 285, 1, 42, 1, 42, 1, 42, 1, 42, 5, 42, 292, 8, 
			42, 10, 42, 12, 42, 295, 9, 42, 1, 42, 1, 42, 1, 42, 1, 42, 1, 42, 1, 
			42, 5, 42, 303, 8, 42, 10, 42, 12, 42, 306, 9, 42, 1, 42, 1, 42, 3, 42, 
			310, 8, 42, 1, 42, 1, 42, 1, 43, 4, 43, 315, 8, 43, 11, 43, 12, 43, 316, 
			1, 43, 1, 43, 1, 44, 1, 44, 3, 44, 323, 8, 44, 1, 44, 4, 44, 326, 8, 
			44, 11, 44, 12, 44, 327, 2, 293, 304, 0, 45, 1, 1, 3, 2, 5, 3, 7, 4, 
			9, 5, 11, 6, 13, 7, 15, 8, 17, 9, 19, 10, 21, 11, 23, 12, 25, 13, 27, 
			14, 29, 15, 31, 16, 33, 17, 35, 18, 37, 19, 39, 20, 41, 21, 43, 22, 45, 
			23, 47, 24, 49, 25, 51, 26, 53, 27, 55, 28, 57, 29, 59, 30, 61, 31, 63, 
			32, 65, 33, 67, 34, 69, 35, 71, 36, 73, 37, 75, 38, 77, 39, 79, 40, 81, 
			41, 83, 42, 85, 43, 87, 44, 89, 0, 1, 0, 8, 3, 0, 10, 10, 13, 13, 37, 
			37, 2, 0, 10, 10, 13, 13, 3, 0, 65, 90, 95, 95, 97, 122, 4, 0, 48, 57, 
			65, 90, 95, 95, 97, 122, 1, 0, 48, 57, 3, 0, 9, 10, 13, 13, 32, 32, 2, 
			0, 69, 69, 101, 101, 2, 0, 43, 43, 45, 45, 343, 0, 1, 1, 0, 0, 0, 0, 
			3, 1, 0, 0, 0, 0, 5, 1, 0, 0, 0, 0, 7, 1, 0, 0, 0, 0, 9, 1, 0, 0, 0, 
			0, 11, 1, 0, 0, 0, 0, 13, 1, 0, 0, 0, 0, 15, 1, 0, 0, 0, 0, 17, 1, 0, 
			0, 0, 0, 19, 1, 0, 0, 0, 0, 21, 1, 0, 0, 0, 0, 23, 1, 0, 0, 0, 0, 25, 
			1, 0, 0, 0, 0, 27, 1, 0, 0, 0, 0, 29, 1, 0, 0, 0, 0, 31, 1, 0, 0, 0, 
			0, 33, 1, 0, 0, 0, 0, 35, 1, 0, 0, 0, 0, 37, 1, 0, 0, 0, 0, 39, 1, 0, 
			0, 0, 0, 41, 1, 0, 0, 0, 0, 43, 1, 0, 0, 0, 0, 45, 1, 0, 0, 0, 0, 47, 
			1, 0, 0, 0, 0, 49, 1, 0, 0, 0, 0, 51, 1, 0, 0, 0, 0, 53, 1, 0, 0, 0, 
			0, 55, 1, 0, 0, 0, 0, 57, 1, 0, 0, 0, 0, 59, 1, 0, 0, 0, 0, 61, 1, 0, 
			0, 0, 0, 63, 1, 0, 0, 0, 0, 65, 1, 0, 0, 0, 0, 67, 1, 0, 0, 0, 0, 69, 
			1, 0, 0, 0, 0, 71, 1, 0, 0, 0, 0, 73, 1, 0, 0, 0, 0, 75, 1, 0, 0, 0, 
			0, 77, 1, 0, 0, 0, 0, 79, 1, 0, 0, 0, 0, 81, 1, 0, 0, 0, 0, 83, 1, 0, 
			0, 0, 0, 85, 1, 0, 0, 0, 0, 87, 1, 0, 0, 0, 1, 91, 1, 0, 0, 0, 3, 97, 
			1, 0, 0, 0, 5, 99, 1, 0, 0, 0, 7, 104, 1, 0, 0, 0, 9, 106, 1, 0, 0, 0, 
			11, 108, 1, 0, 0, 0, 13, 116, 1, 0, 0, 0, 15, 120, 1, 0, 0, 0, 17, 124, 
			1, 0, 0, 0, 19, 126, 1, 0, 0, 0, 21, 128, 1, 0, 0, 0, 23, 132, 1, 0, 
			0, 0, 25, 137, 1, 0, 0, 0, 27, 141, 1, 0, 0, 0, 29, 146, 1, 0, 0, 0, 
			31, 148, 1, 0, 0, 0, 33, 150, 1, 0, 0, 0, 35, 154, 1, 0, 0, 0, 37, 156, 
			1, 0, 0, 0, 39, 158, 1, 0, 0, 0, 41, 162, 1, 0, 0, 0, 43, 166, 1, 0, 
			0, 0, 45, 168, 1, 0, 0, 0, 47, 172, 1, 0, 0, 0, 49, 175, 1, 0, 0, 0, 
			51, 177, 1, 0, 0, 0, 53, 180, 1, 0, 0, 0, 55, 182, 1, 0, 0, 0, 57, 185, 
			1, 0, 0, 0, 59, 189, 1, 0, 0, 0, 61, 192, 1, 0, 0, 0, 63, 196, 1, 0, 
			0, 0, 65, 199, 1, 0, 0, 0, 67, 202, 1, 0, 0, 0, 69, 205, 1, 0, 0, 0, 
			71, 210, 1, 0, 0, 0, 73, 215, 1, 0, 0, 0, 75, 227, 1, 0, 0, 0, 77, 250, 
			1, 0, 0, 0, 79, 252, 1, 0, 0, 0, 81, 280, 1, 0, 0, 0, 83, 283, 1, 0, 
			0, 0, 85, 309, 1, 0, 0, 0, 87, 314, 1, 0, 0, 0, 89, 320, 1, 0, 0, 0, 
			91, 92, 5, 99, 0, 0, 92, 93, 5, 104, 0, 0, 93, 94, 5, 101, 0, 0, 94, 
			95, 5, 99, 0, 0, 95, 96, 5, 107, 0, 0, 96, 2, 1, 0, 0, 0, 97, 98, 5, 
			59, 0, 0, 98, 4, 1, 0, 0, 0, 99, 100, 5, 110, 0, 0, 100, 101, 5, 111, 
			0, 0, 101, 102, 5, 100, 0, 0, 102, 103, 5, 101, 0, 0, 103, 6, 1, 0, 0, 
			0, 104, 105, 5, 40, 0, 0, 105, 8, 1, 0, 0, 0, 106, 107, 5, 41, 0, 0, 
			107, 10, 1, 0, 0, 0, 108, 109, 5, 114, 0, 0, 109, 110, 5, 101, 0, 0, 
			110, 111, 5, 116, 0, 0, 111, 112, 5, 117, 0, 0, 112, 113, 5, 114, 0, 
			0, 113, 114, 5, 110, 0, 0, 114, 115, 5, 115, 0, 0, 115, 12, 1, 0, 0, 
			0, 116, 117, 5, 108, 0, 0, 117, 118, 5, 101, 0, 0, 118, 119, 5, 116, 
			0, 0, 119, 14, 1, 0, 0, 0, 120, 121, 5, 116, 0, 0, 121, 122, 5, 101, 
			0, 0, 122, 123, 5, 108, 0, 0, 123, 16, 1, 0, 0, 0, 124, 125, 5, 44, 0, 
			0, 125, 18, 1, 0, 0, 0, 126, 127, 5, 58, 0, 0, 127, 20, 1, 0, 0, 0, 128, 
			129, 5, 118, 0, 0, 129, 130, 5, 97, 0, 0, 130, 131, 5, 114, 0, 0, 131, 
			22, 1, 0, 0, 0, 132, 133, 5, 98, 0, 0, 133, 134, 5, 111, 0, 0, 134, 135, 
			5, 111, 0, 0, 135, 136, 5, 108, 0, 0, 136, 24, 1, 0, 0, 0, 137, 138, 
			5, 105, 0, 0, 138, 139, 5, 110, 0, 0, 139, 140, 5, 116, 0, 0, 140, 26, 
			1, 0, 0, 0, 141, 142, 5, 114, 0, 0, 142, 143, 5, 101, 0, 0, 143, 144, 
			5, 97, 0, 0, 144, 145, 5, 108, 0, 0, 145, 28, 1, 0, 0, 0, 146, 147, 5, 
			61, 0, 0, 147, 30, 1, 0, 0, 0, 148, 149, 5, 45, 0, 0, 149, 32, 1, 0, 
			0, 0, 150, 151, 5, 112, 0, 0, 151, 152, 5, 114, 0, 0, 152, 153, 5, 101, 
			0, 0, 153, 34, 1, 0, 0, 0, 154, 155, 5, 42, 0, 0, 155, 36, 1, 0, 0, 0, 
			156, 157, 5, 47, 0, 0, 157, 38, 1, 0, 0, 0, 158, 159, 5, 100, 0, 0, 159, 
			160, 5, 105, 0, 0, 160, 161, 5, 118, 0, 0, 161, 40, 1, 0, 0, 0, 162, 
			163, 5, 109, 0, 0, 163, 164, 5, 111, 0, 0, 164, 165, 5, 100, 0, 0, 165, 
			42, 1, 0, 0, 0, 166, 167, 5, 43, 0, 0, 167, 44, 1, 0, 0, 0, 168, 169, 
			5, 110, 0, 0, 169, 170, 5, 111, 0, 0, 170, 171, 5, 116, 0, 0, 171, 46, 
			1, 0, 0, 0, 172, 173, 5, 60, 0, 0, 173, 174, 5, 62, 0, 0, 174, 48, 1, 
			0, 0, 0, 175, 176, 5, 60, 0, 0, 176, 50, 1, 0, 0, 0, 177, 178, 5, 60, 
			0, 0, 178, 179, 5, 61, 0, 0, 179, 52, 1, 0, 0, 0, 180, 181, 5, 62, 0, 
			0, 181, 54, 1, 0, 0, 0, 182, 183, 5, 62, 0, 0, 183, 184, 5, 61, 0, 0, 
			184, 56, 1, 0, 0, 0, 185, 186, 5, 97, 0, 0, 186, 187, 5, 110, 0, 0, 187, 
			188, 5, 100, 0, 0, 188, 58, 1, 0, 0, 0, 189, 190, 5, 111, 0, 0, 190, 
			191, 5, 114, 0, 0, 191, 60, 1, 0, 0, 0, 192, 193, 5, 120, 0, 0, 193, 
			194, 5, 111, 0, 0, 194, 195, 5, 114, 0, 0, 195, 62, 1, 0, 0, 0, 196, 
			197, 5, 61, 0, 0, 197, 198, 5, 62, 0, 0, 198, 64, 1, 0, 0, 0, 199, 200, 
			5, 45, 0, 0, 200, 201, 5, 62, 0, 0, 201, 66, 1, 0, 0, 0, 202, 203, 5, 
			105, 0, 0, 203, 204, 5, 102, 0, 0, 204, 68, 1, 0, 0, 0, 205, 206, 5, 
			116, 0, 0, 206, 207, 5, 104, 0, 0, 207, 208, 5, 101, 0, 0, 208, 209, 
			5, 110, 0, 0, 209, 70, 1, 0, 0, 0, 210, 211, 5, 101, 0, 0, 211, 212, 
			5, 108, 0, 0, 212, 213, 5, 115, 0, 0, 213, 214, 5, 101, 0, 0, 214, 72, 
			1, 0, 0, 0, 215, 216, 5, 45, 0, 0, 216, 217, 5, 45, 0, 0, 217, 218, 5, 
			37, 0, 0, 218, 219, 5, 80, 0, 0, 219, 220, 5, 82, 0, 0, 220, 221, 5, 
			79, 0, 0, 221, 222, 5, 80, 0, 0, 222, 223, 5, 69, 0, 0, 223, 224, 5, 
			82, 0, 0, 224, 225, 5, 84, 0, 0, 225, 226, 5, 89, 0, 0, 226, 74, 1, 0, 
			0, 0, 227, 228, 5, 45, 0, 0, 228, 229, 5, 45, 0, 0, 229, 237, 1, 0, 0, 
			0, 230, 234, 8, 0, 0, 0, 231, 233, 8, 1, 0, 0, 232, 231, 1, 0, 0, 0, 
			233, 236, 1, 0, 0, 0, 234, 232, 1, 0, 0, 0, 234, 235, 1, 0, 0, 0, 235, 
			238, 1, 0, 0, 0, 236, 234, 1, 0, 0, 0, 237, 230, 1, 0, 0, 0, 237, 238, 
			1, 0, 0, 0, 238, 239, 1, 0, 0, 0, 239, 240, 6, 37, 0, 0, 240, 76, 1, 
			0, 0, 0, 241, 242, 5, 116, 0, 0, 242, 243, 5, 114, 0, 0, 243, 244, 5, 
			117, 0, 0, 244, 251, 5, 101, 0, 0, 245, 246, 5, 102, 0, 0, 246, 247, 
			5, 97, 0, 0, 247, 248, 5, 108, 0, 0, 248, 249, 5, 115, 0, 0, 249, 251, 
			5, 101, 0, 0, 250, 241, 1, 0, 0, 0, 250, 245, 1, 0, 0, 0, 251, 78, 1, 
			0, 0, 0, 252, 256, 7, 2, 0, 0, 253, 255, 7, 3, 0, 0, 254, 253, 1, 0, 
			0, 0, 255, 258, 1, 0, 0, 0, 256, 254, 1, 0, 0, 0, 256, 257, 1, 0, 0, 
			0, 257, 80, 1, 0, 0, 0, 258, 256, 1, 0, 0, 0, 259, 261, 7, 4, 0, 0, 260, 
			259, 1, 0, 0, 0, 261, 262, 1, 0, 0, 0, 262, 260, 1, 0, 0, 0, 262, 263, 
			1, 0, 0, 0, 263, 264, 1, 0, 0, 0, 264, 268, 5, 46, 0, 0, 265, 267, 7, 
			4, 0, 0, 266, 265, 1, 0, 0, 0, 267, 270, 1, 0, 0, 0, 268, 266, 1, 0, 
			0, 0, 268, 269, 1, 0, 0, 0, 269, 272, 1, 0, 0, 0, 270, 268, 1, 0, 0, 
			0, 271, 273, 3, 89, 44, 0, 272, 271, 1, 0, 0, 0, 272, 273, 1, 0, 0, 0, 
			273, 281, 1, 0, 0, 0, 274, 276, 7, 4, 0, 0, 275, 274, 1, 0, 0, 0, 276, 
			277, 1, 0, 0, 0, 277, 275, 1, 0, 0, 0, 277, 278, 1, 0, 0, 0, 278, 279, 
			1, 0, 0, 0, 279, 281, 3, 89, 44, 0, 280, 260, 1, 0, 0, 0, 280, 275, 1, 
			0, 0, 0, 281, 82, 1, 0, 0, 0, 282, 284, 7, 4, 0, 0, 283, 282, 1, 0, 0, 
			0, 284, 285, 1, 0, 0, 0, 285, 283, 1, 0, 0, 0, 285, 286, 1, 0, 0, 0, 
			286, 84, 1, 0, 0, 0, 287, 288, 5, 40, 0, 0, 288, 289, 5, 42, 0, 0, 289, 
			293, 1, 0, 0, 0, 290, 292, 9, 0, 0, 0, 291, 290, 1, 0, 0, 0, 292, 295, 
			1, 0, 0, 0, 293, 294, 1, 0, 0, 0, 293, 291, 1, 0, 0, 0, 294, 296, 1, 
			0, 0, 0, 295, 293, 1, 0, 0, 0, 296, 297, 5, 42, 0, 0, 297, 310, 5, 41, 
			0, 0, 298, 299, 5, 47, 0, 0, 299, 300, 5, 42, 0, 0, 300, 304, 1, 0, 0, 
			0, 301, 303, 9, 0, 0, 0, 302, 301, 1, 0, 0, 0, 303, 306, 1, 0, 0, 0, 
			304, 305, 1, 0, 0, 0, 304, 302, 1, 0, 0, 0, 305, 307, 1, 0, 0, 0, 306, 
			304, 1, 0, 0, 0, 307, 308, 5, 42, 0, 0, 308, 310, 5, 47, 0, 0, 309, 287, 
			1, 0, 0, 0, 309, 298, 1, 0, 0, 0, 310, 311, 1, 0, 0, 0, 311, 312, 6, 
			42, 0, 0, 312, 86, 1, 0, 0, 0, 313, 315, 7, 5, 0, 0, 314, 313, 1, 0, 
			0, 0, 315, 316, 1, 0, 0, 0, 316, 314, 1, 0, 0, 0, 316, 317, 1, 0, 0, 
			0, 317, 318, 1, 0, 0, 0, 318, 319, 6, 43, 1, 0, 319, 88, 1, 0, 0, 0, 
			320, 322, 7, 6, 0, 0, 321, 323, 7, 7, 0, 0, 322, 321, 1, 0, 0, 0, 322, 
			323, 1, 0, 0, 0, 323, 325, 1, 0, 0, 0, 324, 326, 7, 4, 0, 0, 325, 324, 
			1, 0, 0, 0, 326, 327, 1, 0, 0, 0, 327, 325, 1, 0, 0, 0, 327, 328, 1, 
			0, 0, 0, 328, 90, 1, 0, 0, 0, 17, 0, 234, 237, 250, 256, 262, 268, 272, 
			277, 280, 285, 293, 304, 309, 316, 322, 327, 2, 0, 1, 0, 6, 0, 0
		];
	}