// Generated from Kind2.g4 by ANTLR 4.13.2
#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(non_upper_case_globals)]
#![allow(nonstandard_style)]
#![allow(unused_imports)]
#![allow(unused_mut)]
#![allow(unused_braces)]
#![allow(unused_parens)]
use antlr4rust::PredictionContextCache;
use antlr4rust::parser::{Parser, BaseParser, ParserRecog, ParserNodeType};
use antlr4rust::token_stream::TokenStream;
use antlr4rust::TokenSource;
use antlr4rust::parser_atn_simulator::ParserATNSimulator;
use antlr4rust::errors::*;
use antlr4rust::rule_context::{BaseRuleContext, CustomRuleContext, RuleContext};
use antlr4rust::recognizer::{Recognizer,Actions};
use antlr4rust::atn_deserializer::ATNDeserializer;
use antlr4rust::dfa::DFA;
use antlr4rust::atn::{ATN, INVALID_ALT};
use antlr4rust::error_strategy::{ErrorStrategy, DefaultErrorStrategy};
use antlr4rust::parser_rule_context::{BaseParserRuleContext, ParserRuleContext,cast,cast_mut};
use antlr4rust::tree::*;
use antlr4rust::token::{TOKEN_EOF,OwningToken,Token};
use antlr4rust::int_stream::EOF;
use antlr4rust::vocabulary::{Vocabulary,VocabularyImpl};
use antlr4rust::token_factory::{CommonTokenFactory,TokenFactory, TokenAware};
use super::kind2listener::*;
use antlr4rust::lazy_static;
use antlr4rust::{TidAble,TidExt};

use std::marker::PhantomData;
use std::sync::Arc;
use std::rc::Rc;
use std::convert::TryFrom;
use std::cell::RefCell;
use std::ops::{DerefMut, Deref};
use std::borrow::{Borrow,BorrowMut};
use std::any::{Any,TypeId};

const _: () = {
    assert!(
        antlr4rust::const_check::version("0", "6"),
        "Incompatible version: either switch to v0.6 or regenerate with this version"
    );
};

		pub const Kind2_T__0:i32=1; 
		pub const Kind2_T__1:i32=2; 
		pub const Kind2_T__2:i32=3; 
		pub const Kind2_T__3:i32=4; 
		pub const Kind2_T__4:i32=5; 
		pub const Kind2_T__5:i32=6; 
		pub const Kind2_T__6:i32=7; 
		pub const Kind2_T__7:i32=8; 
		pub const Kind2_T__8:i32=9; 
		pub const Kind2_T__9:i32=10; 
		pub const Kind2_T__10:i32=11; 
		pub const Kind2_T__11:i32=12; 
		pub const Kind2_T__12:i32=13; 
		pub const Kind2_T__13:i32=14; 
		pub const Kind2_T__14:i32=15; 
		pub const Kind2_T__15:i32=16; 
		pub const Kind2_T__16:i32=17; 
		pub const Kind2_T__17:i32=18; 
		pub const Kind2_T__18:i32=19; 
		pub const Kind2_T__19:i32=20; 
		pub const Kind2_T__20:i32=21; 
		pub const Kind2_T__21:i32=22; 
		pub const Kind2_T__22:i32=23; 
		pub const Kind2_T__23:i32=24; 
		pub const Kind2_T__24:i32=25; 
		pub const Kind2_T__25:i32=26; 
		pub const Kind2_T__26:i32=27; 
		pub const Kind2_T__27:i32=28; 
		pub const Kind2_T__28:i32=29; 
		pub const Kind2_T__29:i32=30; 
		pub const Kind2_T__30:i32=31; 
		pub const Kind2_T__31:i32=32; 
		pub const Kind2_T__32:i32=33; 
		pub const Kind2_T__33:i32=34; 
		pub const Kind2_T__34:i32=35; 
		pub const Kind2_T__35:i32=36; 
		pub const Kind2_T__36:i32=37; 
		pub const Kind2_T__37:i32=38; 
		pub const Kind2_T__38:i32=39; 
		pub const Kind2_T__39:i32=40; 
		pub const Kind2_T__40:i32=41; 
		pub const Kind2_T__41:i32=42; 
		pub const Kind2_T__42:i32=43; 
		pub const Kind2_T__43:i32=44; 
		pub const Kind2_T__44:i32=45; 
		pub const Kind2_T__45:i32=46; 
		pub const Kind2_T__46:i32=47; 
		pub const Kind2_T__47:i32=48; 
		pub const Kind2_PROPERTY:i32=49; 
		pub const Kind2_SL_COMMENT:i32=50; 
		pub const Kind2_BOOL:i32=51; 
		pub const Kind2_IDENT:i32=52; 
		pub const Kind2_REAL:i32=53; 
		pub const Kind2_INT:i32=54; 
		pub const Kind2_STRING:i32=55; 
		pub const Kind2_ML_COMMENT:i32=56; 
		pub const Kind2_WS:i32=57;
	pub const Kind2_EOF:i32=EOF;
	pub const RULE_bodyItem:usize = 0; 
	pub const RULE_property:usize = 1; 
	pub const RULE_program:usize = 2; 
	pub const RULE_include:usize = 3; 
	pub const RULE_declaration:usize = 4; 
	pub const RULE_constDecl:usize = 5; 
	pub const RULE_constDef:usize = 6; 
	pub const RULE_typeDecl:usize = 7; 
	pub const RULE_typeDef:usize = 8; 
	pub const RULE_nodeDecl:usize = 9; 
	pub const RULE_paramList:usize = 10; 
	pub const RULE_paramGroup:usize = 11; 
	pub const RULE_localDecl:usize = 12; 
	pub const RULE_typeName:usize = 13; 
	pub const RULE_equation:usize = 14; 
	pub const RULE_lhs:usize = 15; 
	pub const RULE_assertion:usize = 16; 
	pub const RULE_expr:usize = 17;
	pub const ruleNames: [&'static str; 18] =  [
		"bodyItem", "property", "program", "include", "declaration", "constDecl", 
		"constDef", "typeDecl", "typeDef", "nodeDecl", "paramList", "paramGroup", 
		"localDecl", "typeName", "equation", "lhs", "assertion", "expr"
	];


	pub const _LITERAL_NAMES: [Option<&'static str>;50] = [
		None, Some("'check'"), Some("';'"), Some("'include'"), Some("'const'"), 
		Some("','"), Some("':'"), Some("'='"), Some("'type'"), Some("'node'"), 
		Some("'function'"), Some("'('"), Some("')'"), Some("'returns'"), Some("'let'"), 
		Some("'tel'"), Some("'var'"), Some("'bool'"), Some("'int'"), Some("'real'"), 
		Some("'=='"), Some("':='"), Some("'assert'"), Some("'not'"), Some("'!'"), 
		Some("'pre'"), Some("'fby'"), Some("'*'"), Some("'/'"), Some("'div'"), 
		Some("'mod'"), Some("'-'"), Some("'+'"), Some("'<>'"), Some("'<'"), Some("'<='"), 
		Some("'>'"), Some("'>='"), Some("'!='"), Some("'and'"), Some("'&&'"), 
		Some("'or'"), Some("'xor'"), Some("'||'"), Some("'=>'"), Some("'->'"), 
		Some("'if'"), Some("'then'"), Some("'else'"), Some("'--%PROPERTY'")
	];
	pub const _SYMBOLIC_NAMES: [Option<&'static str>;58]  = [
		None, None, None, None, None, None, None, None, None, None, None, None, 
		None, None, None, None, None, None, None, None, None, None, None, None, 
		None, None, None, None, None, None, None, None, None, None, None, None, 
		None, None, None, None, None, None, None, None, None, None, None, None, 
		None, Some("PROPERTY"), Some("SL_COMMENT"), Some("BOOL"), Some("IDENT"), 
		Some("REAL"), Some("INT"), Some("STRING"), Some("ML_COMMENT"), Some("WS")
	];
	lazy_static!{
	    static ref _shared_context_cache: Arc<PredictionContextCache> = Arc::new(PredictionContextCache::new());
		static ref VOCABULARY: Box<dyn Vocabulary> = Box::new(VocabularyImpl::new(_LITERAL_NAMES.iter(), _SYMBOLIC_NAMES.iter(), None));
	}


type BaseParserType<'input, I> =
	BaseParser<'input,Kind2ParserExt<'input>, I, Kind2ParserContextType , dyn Kind2Listener<'input> + 'input >;

type TokenType<'input> = <LocalTokenFactory<'input> as TokenFactory<'input>>::Tok;
pub type LocalTokenFactory<'input> = CommonTokenFactory;

pub type Kind2TreeWalker<'input,'a> =
	ParseTreeWalker<'input, 'a, Kind2ParserContextType , dyn Kind2Listener<'input> + 'a>;

/// Parser for Kind2 grammar
pub struct Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	base:BaseParserType<'input,I>,
	interpreter:Rc<ParserATNSimulator>,
	_shared_context_cache: Box<PredictionContextCache>,
    pub err_handler: Box<dyn ErrorStrategy<'input,BaseParserType<'input,I> > >,
}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
    pub fn set_error_strategy(&mut self, strategy: Box<dyn ErrorStrategy<'input,BaseParserType<'input,I> > >) {
        self.err_handler = strategy
    }

    pub fn with_strategy(input: I, strategy: Box<dyn ErrorStrategy<'input,BaseParserType<'input,I> > >) -> Self {
		let interpreter = Rc::new(ParserATNSimulator::new(
			_ATN.clone(),
			_decision_to_DFA.clone(),
			_shared_context_cache.clone(),
		));
		Self {
			base: BaseParser::new_base_parser(
				input,
				Rc::clone(&interpreter),
				Kind2ParserExt{
					_pd: Default::default(),
				}
			),
			interpreter,
            _shared_context_cache: Box::new(PredictionContextCache::new()),
            err_handler: strategy,
        }
    }

}

type DynStrategy<'input,I> = Box<dyn ErrorStrategy<'input,BaseParserType<'input,I>> + 'input>;

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
    pub fn with_dyn_strategy(input: I) -> Self{
    	Self::with_strategy(input,Box::new(DefaultErrorStrategy::new()))
    }
}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
    pub fn new(input: I) -> Self{
    	Self::with_strategy(input,Box::new(DefaultErrorStrategy::new()))
    }
}

/// Trait for monomorphized trait object that corresponds to the nodes of parse tree generated for Kind2Parser
pub trait Kind2ParserContext<'input>:
	for<'x> Listenable<dyn Kind2Listener<'input> + 'x > + 
	ParserRuleContext<'input, TF=LocalTokenFactory<'input>, Ctx=Kind2ParserContextType>
{}

antlr4rust::coerce_from!{ 'input : Kind2ParserContext<'input> }

impl<'input> Kind2ParserContext<'input> for TerminalNode<'input,Kind2ParserContextType> {}
impl<'input> Kind2ParserContext<'input> for ErrorNode<'input,Kind2ParserContextType> {}

antlr4rust::tid! { impl<'input> TidAble<'input> for dyn Kind2ParserContext<'input> + 'input }

antlr4rust::tid! { impl<'input> TidAble<'input> for dyn Kind2Listener<'input> + 'input }

pub struct Kind2ParserContextType;
antlr4rust::tid!{Kind2ParserContextType}

impl<'input> ParserNodeType<'input> for Kind2ParserContextType{
	type TF = LocalTokenFactory<'input>;
	type Type = dyn Kind2ParserContext<'input> + 'input;
}

impl<'input, I> Deref for Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
    type Target = BaseParserType<'input,I>;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl<'input, I> DerefMut for Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

pub struct Kind2ParserExt<'input>{
	_pd: PhantomData<&'input str>,
}

impl<'input> Kind2ParserExt<'input>{
}
antlr4rust::tid! { Kind2ParserExt<'a> }

impl<'input> TokenAware<'input> for Kind2ParserExt<'input>{
	type TF = LocalTokenFactory<'input>;
}

impl<'input,I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>> ParserRecog<'input, BaseParserType<'input,I>> for Kind2ParserExt<'input>{}

impl<'input,I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>> Actions<'input, BaseParserType<'input,I>> for Kind2ParserExt<'input>{
	fn get_grammar_file_name(&self) -> & str{ "Kind2.g4"}

   	fn get_rule_names(&self) -> &[& str] {&ruleNames}

   	fn get_vocabulary(&self) -> &dyn Vocabulary { &**VOCABULARY }
	fn sempred(_localctx: Option<&(dyn Kind2ParserContext<'input> + 'input)>, rule_index: i32, pred_index: i32,
			   recog:&mut BaseParserType<'input,I>
	)->bool{
		match rule_index {
					17 => Kind2Parser::<'input,I>::expr_sempred(_localctx.and_then(|x|x.downcast_ref()), pred_index, recog),
			_ => true
		}
	}
}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	fn expr_sempred(_localctx: Option<&ExprContext<'input>>, pred_index:i32,
						recog:&mut <Self as Deref>::Target
		) -> bool {
		match pred_index {
				0=>{
					recog.precpred(None, 10)
				}
				1=>{
					recog.precpred(None, 9)
				}
				2=>{
					recog.precpred(None, 7)
				}
				3=>{
					recog.precpred(None, 6)
				}
				4=>{
					recog.precpred(None, 5)
				}
				5=>{
					recog.precpred(None, 4)
				}
				6=>{
					recog.precpred(None, 3)
				}
				7=>{
					recog.precpred(None, 2)
				}
			_ => true
		}
	}
}
//------------------- bodyItem ----------------
pub type BodyItemContextAll<'input> = BodyItemContext<'input>;


pub type BodyItemContext<'input> = BaseParserRuleContext<'input,BodyItemContextExt<'input>>;

#[derive(Clone)]
pub struct BodyItemContextExt<'input>{
ph:PhantomData<&'input str>
}

impl<'input> Kind2ParserContext<'input> for BodyItemContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for BodyItemContext<'input>{
		fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.enter_every_rule(self)?;
			listener.enter_bodyItem(self);
			Ok(())
		}fn exit(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.exit_bodyItem(self);
			listener.exit_every_rule(self)?;
			Ok(())
		}
}

impl<'input> CustomRuleContext<'input> for BodyItemContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_bodyItem }
	//fn type_rule_index() -> usize where Self: Sized { RULE_bodyItem }
}
antlr4rust::tid!{BodyItemContextExt<'a>}

impl<'input> BodyItemContextExt<'input>{
	fn new(parent: Option<Rc<dyn Kind2ParserContext<'input> + 'input > >, invoking_state: i32) -> Rc<BodyItemContextAll<'input>> {
		Rc::new(
			BaseParserRuleContext::new_parser_ctx(parent, invoking_state,BodyItemContextExt{

				ph:PhantomData
			}),
		)
	}
}

pub trait BodyItemContextAttrs<'input>: Kind2ParserContext<'input> + BorrowMut<BodyItemContextExt<'input>>{

fn equation(&self) -> Option<Rc<EquationContextAll<'input>>> where Self:Sized{
	self.child_of_type(0)
}
fn assertion(&self) -> Option<Rc<AssertionContextAll<'input>>> where Self:Sized{
	self.child_of_type(0)
}
fn property(&self) -> Option<Rc<PropertyContextAll<'input>>> where Self:Sized{
	self.child_of_type(0)
}

}

impl<'input> BodyItemContextAttrs<'input> for BodyItemContext<'input>{}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	pub fn bodyItem(&mut self,)
	-> Result<Rc<BodyItemContextAll<'input>>,ANTLRError> {
		let mut recog = self;
		let _parentctx = recog.ctx.take();
		let mut _localctx = BodyItemContextExt::new(_parentctx.clone(), recog.base.get_state());
        recog.base.enter_rule(_localctx.clone(), 0, RULE_bodyItem);
        let mut _localctx: Rc<BodyItemContextAll> = _localctx;
		let result: Result<(), ANTLRError> = (|| {

			recog.base.set_state(39);
			recog.err_handler.sync(&mut recog.base)?;
			match recog.base.input.la(1) {
			Kind2_T__10 |Kind2_IDENT 
				=> {
					//recog.base.enter_outer_alt(_localctx.clone(), 1)?;
					recog.base.enter_outer_alt(None, 1)?;
					{
					/*InvokeRule equation*/
					recog.base.set_state(36);
					recog.equation()?;

					}
				}

			Kind2_T__21 
				=> {
					//recog.base.enter_outer_alt(_localctx.clone(), 2)?;
					recog.base.enter_outer_alt(None, 2)?;
					{
					/*InvokeRule assertion*/
					recog.base.set_state(37);
					recog.assertion()?;

					}
				}

			Kind2_T__0 |Kind2_PROPERTY 
				=> {
					//recog.base.enter_outer_alt(_localctx.clone(), 3)?;
					recog.base.enter_outer_alt(None, 3)?;
					{
					/*InvokeRule property*/
					recog.base.set_state(38);
					recog.property()?;

					}
				}

				_ => Err(ANTLRError::NoAltError(NoViableAltError::new(&mut recog.base)))?
			}
			Ok(())
		})();
		match result {
		Ok(_)=>{},
        Err(e @ ANTLRError::FallThrough(_)) => return Err(e),
		Err(ref re) => {
				//_localctx.exception = re;
				recog.err_handler.report_error(&mut recog.base, re);
				recog.err_handler.recover(&mut recog.base, re)?;
			}
		}
		recog.base.exit_rule()?;

		Ok(_localctx)
	}
}
//------------------- property ----------------
pub type PropertyContextAll<'input> = PropertyContext<'input>;


pub type PropertyContext<'input> = BaseParserRuleContext<'input,PropertyContextExt<'input>>;

#[derive(Clone)]
pub struct PropertyContextExt<'input>{
ph:PhantomData<&'input str>
}

impl<'input> Kind2ParserContext<'input> for PropertyContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for PropertyContext<'input>{
		fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.enter_every_rule(self)?;
			listener.enter_property(self);
			Ok(())
		}fn exit(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.exit_property(self);
			listener.exit_every_rule(self)?;
			Ok(())
		}
}

impl<'input> CustomRuleContext<'input> for PropertyContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_property }
	//fn type_rule_index() -> usize where Self: Sized { RULE_property }
}
antlr4rust::tid!{PropertyContextExt<'a>}

impl<'input> PropertyContextExt<'input>{
	fn new(parent: Option<Rc<dyn Kind2ParserContext<'input> + 'input > >, invoking_state: i32) -> Rc<PropertyContextAll<'input>> {
		Rc::new(
			BaseParserRuleContext::new_parser_ctx(parent, invoking_state,PropertyContextExt{

				ph:PhantomData
			}),
		)
	}
}

pub trait PropertyContextAttrs<'input>: Kind2ParserContext<'input> + BorrowMut<PropertyContextExt<'input>>{

fn expr(&self) -> Option<Rc<ExprContextAll<'input>>> where Self:Sized{
	self.child_of_type(0)
}
/// Retrieves first TerminalNode corresponding to token PROPERTY
/// Returns `None` if there is no child corresponding to token PROPERTY
fn PROPERTY(&self) -> Option<Rc<TerminalNode<'input,Kind2ParserContextType>>> where Self:Sized{
	self.get_token(Kind2_PROPERTY, 0)
}

}

impl<'input> PropertyContextAttrs<'input> for PropertyContext<'input>{}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	pub fn property(&mut self,)
	-> Result<Rc<PropertyContextAll<'input>>,ANTLRError> {
		let mut recog = self;
		let _parentctx = recog.ctx.take();
		let mut _localctx = PropertyContextExt::new(_parentctx.clone(), recog.base.get_state());
        recog.base.enter_rule(_localctx.clone(), 2, RULE_property);
        let mut _localctx: Rc<PropertyContextAll> = _localctx;
		let result: Result<(), ANTLRError> = (|| {

			recog.base.set_state(49);
			recog.err_handler.sync(&mut recog.base)?;
			match recog.base.input.la(1) {
			Kind2_T__0 
				=> {
					//recog.base.enter_outer_alt(_localctx.clone(), 1)?;
					recog.base.enter_outer_alt(None, 1)?;
					{
					recog.base.set_state(41);
					recog.base.match_token(Kind2_T__0,&mut recog.err_handler)?;

					/*InvokeRule expr*/
					recog.base.set_state(42);
					recog.expr_rec(0)?;

					recog.base.set_state(43);
					recog.base.match_token(Kind2_T__1,&mut recog.err_handler)?;

					}
				}

			Kind2_PROPERTY 
				=> {
					//recog.base.enter_outer_alt(_localctx.clone(), 2)?;
					recog.base.enter_outer_alt(None, 2)?;
					{
					recog.base.set_state(45);
					recog.base.match_token(Kind2_PROPERTY,&mut recog.err_handler)?;

					/*InvokeRule expr*/
					recog.base.set_state(46);
					recog.expr_rec(0)?;

					recog.base.set_state(47);
					recog.base.match_token(Kind2_T__1,&mut recog.err_handler)?;

					}
				}

				_ => Err(ANTLRError::NoAltError(NoViableAltError::new(&mut recog.base)))?
			}
			Ok(())
		})();
		match result {
		Ok(_)=>{},
        Err(e @ ANTLRError::FallThrough(_)) => return Err(e),
		Err(ref re) => {
				//_localctx.exception = re;
				recog.err_handler.report_error(&mut recog.base, re);
				recog.err_handler.recover(&mut recog.base, re)?;
			}
		}
		recog.base.exit_rule()?;

		Ok(_localctx)
	}
}
//------------------- program ----------------
pub type ProgramContextAll<'input> = ProgramContext<'input>;


pub type ProgramContext<'input> = BaseParserRuleContext<'input,ProgramContextExt<'input>>;

#[derive(Clone)]
pub struct ProgramContextExt<'input>{
ph:PhantomData<&'input str>
}

impl<'input> Kind2ParserContext<'input> for ProgramContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for ProgramContext<'input>{
		fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.enter_every_rule(self)?;
			listener.enter_program(self);
			Ok(())
		}fn exit(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.exit_program(self);
			listener.exit_every_rule(self)?;
			Ok(())
		}
}

impl<'input> CustomRuleContext<'input> for ProgramContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_program }
	//fn type_rule_index() -> usize where Self: Sized { RULE_program }
}
antlr4rust::tid!{ProgramContextExt<'a>}

impl<'input> ProgramContextExt<'input>{
	fn new(parent: Option<Rc<dyn Kind2ParserContext<'input> + 'input > >, invoking_state: i32) -> Rc<ProgramContextAll<'input>> {
		Rc::new(
			BaseParserRuleContext::new_parser_ctx(parent, invoking_state,ProgramContextExt{

				ph:PhantomData
			}),
		)
	}
}

pub trait ProgramContextAttrs<'input>: Kind2ParserContext<'input> + BorrowMut<ProgramContextExt<'input>>{

/// Retrieves first TerminalNode corresponding to token EOF
/// Returns `None` if there is no child corresponding to token EOF
fn EOF(&self) -> Option<Rc<TerminalNode<'input,Kind2ParserContextType>>> where Self:Sized{
	self.get_token(Kind2_EOF, 0)
}
fn include_all(&self) ->  Vec<Rc<IncludeContextAll<'input>>> where Self:Sized{
	self.children_of_type()
}
fn include(&self, i: usize) -> Option<Rc<IncludeContextAll<'input>>> where Self:Sized{
	self.child_of_type(i)
}
fn declaration_all(&self) ->  Vec<Rc<DeclarationContextAll<'input>>> where Self:Sized{
	self.children_of_type()
}
fn declaration(&self, i: usize) -> Option<Rc<DeclarationContextAll<'input>>> where Self:Sized{
	self.child_of_type(i)
}

}

impl<'input> ProgramContextAttrs<'input> for ProgramContext<'input>{}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	pub fn program(&mut self,)
	-> Result<Rc<ProgramContextAll<'input>>,ANTLRError> {
		let mut recog = self;
		let _parentctx = recog.ctx.take();
		let mut _localctx = ProgramContextExt::new(_parentctx.clone(), recog.base.get_state());
        recog.base.enter_rule(_localctx.clone(), 4, RULE_program);
        let mut _localctx: Rc<ProgramContextAll> = _localctx;
		let mut _la: i32 = -1;
		let result: Result<(), ANTLRError> = (|| {

			//recog.base.enter_outer_alt(_localctx.clone(), 1)?;
			recog.base.enter_outer_alt(None, 1)?;
			{
			recog.base.set_state(55);
			recog.err_handler.sync(&mut recog.base)?;
			_la = recog.base.input.la(1);
			while (((_la) & !0x3f) == 0 && ((1usize << _la) & 1816) != 0) {
				{
				recog.base.set_state(53);
				recog.err_handler.sync(&mut recog.base)?;
				match recog.base.input.la(1) {
				Kind2_T__2 
					=> {
						{
						/*InvokeRule include*/
						recog.base.set_state(51);
						recog.include()?;

						}
					}

				Kind2_T__3 |Kind2_T__7 |Kind2_T__8 |Kind2_T__9 
					=> {
						{
						/*InvokeRule declaration*/
						recog.base.set_state(52);
						recog.declaration()?;

						}
					}

					_ => Err(ANTLRError::NoAltError(NoViableAltError::new(&mut recog.base)))?
				}
				}
				recog.base.set_state(57);
				recog.err_handler.sync(&mut recog.base)?;
				_la = recog.base.input.la(1);
			}
			recog.base.set_state(58);
			recog.base.match_token(Kind2_EOF,&mut recog.err_handler)?;

			}
			Ok(())
		})();
		match result {
		Ok(_)=>{},
        Err(e @ ANTLRError::FallThrough(_)) => return Err(e),
		Err(ref re) => {
				//_localctx.exception = re;
				recog.err_handler.report_error(&mut recog.base, re);
				recog.err_handler.recover(&mut recog.base, re)?;
			}
		}
		recog.base.exit_rule()?;

		Ok(_localctx)
	}
}
//------------------- include ----------------
pub type IncludeContextAll<'input> = IncludeContext<'input>;


pub type IncludeContext<'input> = BaseParserRuleContext<'input,IncludeContextExt<'input>>;

#[derive(Clone)]
pub struct IncludeContextExt<'input>{
	pub path: Option<TokenType<'input>>,
ph:PhantomData<&'input str>
}

impl<'input> Kind2ParserContext<'input> for IncludeContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for IncludeContext<'input>{
		fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.enter_every_rule(self)?;
			listener.enter_include(self);
			Ok(())
		}fn exit(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.exit_include(self);
			listener.exit_every_rule(self)?;
			Ok(())
		}
}

impl<'input> CustomRuleContext<'input> for IncludeContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_include }
	//fn type_rule_index() -> usize where Self: Sized { RULE_include }
}
antlr4rust::tid!{IncludeContextExt<'a>}

impl<'input> IncludeContextExt<'input>{
	fn new(parent: Option<Rc<dyn Kind2ParserContext<'input> + 'input > >, invoking_state: i32) -> Rc<IncludeContextAll<'input>> {
		Rc::new(
			BaseParserRuleContext::new_parser_ctx(parent, invoking_state,IncludeContextExt{
				path: None, 

				ph:PhantomData
			}),
		)
	}
}

pub trait IncludeContextAttrs<'input>: Kind2ParserContext<'input> + BorrowMut<IncludeContextExt<'input>>{

/// Retrieves first TerminalNode corresponding to token STRING
/// Returns `None` if there is no child corresponding to token STRING
fn STRING(&self) -> Option<Rc<TerminalNode<'input,Kind2ParserContextType>>> where Self:Sized{
	self.get_token(Kind2_STRING, 0)
}

}

impl<'input> IncludeContextAttrs<'input> for IncludeContext<'input>{}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	pub fn include(&mut self,)
	-> Result<Rc<IncludeContextAll<'input>>,ANTLRError> {
		let mut recog = self;
		let _parentctx = recog.ctx.take();
		let mut _localctx = IncludeContextExt::new(_parentctx.clone(), recog.base.get_state());
        recog.base.enter_rule(_localctx.clone(), 6, RULE_include);
        let mut _localctx: Rc<IncludeContextAll> = _localctx;
		let mut _la: i32 = -1;
		let result: Result<(), ANTLRError> = (|| {

			//recog.base.enter_outer_alt(_localctx.clone(), 1)?;
			recog.base.enter_outer_alt(None, 1)?;
			{
			recog.base.set_state(60);
			recog.base.match_token(Kind2_T__2,&mut recog.err_handler)?;

			recog.base.set_state(61);
			let tmp = recog.base.match_token(Kind2_STRING,&mut recog.err_handler)?;
			// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
			(unsafe { cast_mut::<IncludeContext >(&mut _localctx) }).path = Some(tmp.clone());
			  

			recog.base.set_state(63);
			recog.err_handler.sync(&mut recog.base)?;
			_la = recog.base.input.la(1);
			if _la==Kind2_T__1 {
				{
				recog.base.set_state(62);
				recog.base.match_token(Kind2_T__1,&mut recog.err_handler)?;

				}
			}

			}
			Ok(())
		})();
		match result {
		Ok(_)=>{},
        Err(e @ ANTLRError::FallThrough(_)) => return Err(e),
		Err(ref re) => {
				//_localctx.exception = re;
				recog.err_handler.report_error(&mut recog.base, re);
				recog.err_handler.recover(&mut recog.base, re)?;
			}
		}
		recog.base.exit_rule()?;

		Ok(_localctx)
	}
}
//------------------- declaration ----------------
pub type DeclarationContextAll<'input> = DeclarationContext<'input>;


pub type DeclarationContext<'input> = BaseParserRuleContext<'input,DeclarationContextExt<'input>>;

#[derive(Clone)]
pub struct DeclarationContextExt<'input>{
ph:PhantomData<&'input str>
}

impl<'input> Kind2ParserContext<'input> for DeclarationContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for DeclarationContext<'input>{
		fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.enter_every_rule(self)?;
			listener.enter_declaration(self);
			Ok(())
		}fn exit(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.exit_declaration(self);
			listener.exit_every_rule(self)?;
			Ok(())
		}
}

impl<'input> CustomRuleContext<'input> for DeclarationContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_declaration }
	//fn type_rule_index() -> usize where Self: Sized { RULE_declaration }
}
antlr4rust::tid!{DeclarationContextExt<'a>}

impl<'input> DeclarationContextExt<'input>{
	fn new(parent: Option<Rc<dyn Kind2ParserContext<'input> + 'input > >, invoking_state: i32) -> Rc<DeclarationContextAll<'input>> {
		Rc::new(
			BaseParserRuleContext::new_parser_ctx(parent, invoking_state,DeclarationContextExt{

				ph:PhantomData
			}),
		)
	}
}

pub trait DeclarationContextAttrs<'input>: Kind2ParserContext<'input> + BorrowMut<DeclarationContextExt<'input>>{

fn constDecl(&self) -> Option<Rc<ConstDeclContextAll<'input>>> where Self:Sized{
	self.child_of_type(0)
}
fn typeDecl(&self) -> Option<Rc<TypeDeclContextAll<'input>>> where Self:Sized{
	self.child_of_type(0)
}
fn nodeDecl(&self) -> Option<Rc<NodeDeclContextAll<'input>>> where Self:Sized{
	self.child_of_type(0)
}

}

impl<'input> DeclarationContextAttrs<'input> for DeclarationContext<'input>{}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	pub fn declaration(&mut self,)
	-> Result<Rc<DeclarationContextAll<'input>>,ANTLRError> {
		let mut recog = self;
		let _parentctx = recog.ctx.take();
		let mut _localctx = DeclarationContextExt::new(_parentctx.clone(), recog.base.get_state());
        recog.base.enter_rule(_localctx.clone(), 8, RULE_declaration);
        let mut _localctx: Rc<DeclarationContextAll> = _localctx;
		let result: Result<(), ANTLRError> = (|| {

			recog.base.set_state(68);
			recog.err_handler.sync(&mut recog.base)?;
			match recog.base.input.la(1) {
			Kind2_T__3 
				=> {
					//recog.base.enter_outer_alt(_localctx.clone(), 1)?;
					recog.base.enter_outer_alt(None, 1)?;
					{
					/*InvokeRule constDecl*/
					recog.base.set_state(65);
					recog.constDecl()?;

					}
				}

			Kind2_T__7 
				=> {
					//recog.base.enter_outer_alt(_localctx.clone(), 2)?;
					recog.base.enter_outer_alt(None, 2)?;
					{
					/*InvokeRule typeDecl*/
					recog.base.set_state(66);
					recog.typeDecl()?;

					}
				}

			Kind2_T__8 |Kind2_T__9 
				=> {
					//recog.base.enter_outer_alt(_localctx.clone(), 3)?;
					recog.base.enter_outer_alt(None, 3)?;
					{
					/*InvokeRule nodeDecl*/
					recog.base.set_state(67);
					recog.nodeDecl()?;

					}
				}

				_ => Err(ANTLRError::NoAltError(NoViableAltError::new(&mut recog.base)))?
			}
			Ok(())
		})();
		match result {
		Ok(_)=>{},
        Err(e @ ANTLRError::FallThrough(_)) => return Err(e),
		Err(ref re) => {
				//_localctx.exception = re;
				recog.err_handler.report_error(&mut recog.base, re);
				recog.err_handler.recover(&mut recog.base, re)?;
			}
		}
		recog.base.exit_rule()?;

		Ok(_localctx)
	}
}
//------------------- constDecl ----------------
pub type ConstDeclContextAll<'input> = ConstDeclContext<'input>;


pub type ConstDeclContext<'input> = BaseParserRuleContext<'input,ConstDeclContextExt<'input>>;

#[derive(Clone)]
pub struct ConstDeclContextExt<'input>{
ph:PhantomData<&'input str>
}

impl<'input> Kind2ParserContext<'input> for ConstDeclContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for ConstDeclContext<'input>{
		fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.enter_every_rule(self)?;
			listener.enter_constDecl(self);
			Ok(())
		}fn exit(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.exit_constDecl(self);
			listener.exit_every_rule(self)?;
			Ok(())
		}
}

impl<'input> CustomRuleContext<'input> for ConstDeclContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_constDecl }
	//fn type_rule_index() -> usize where Self: Sized { RULE_constDecl }
}
antlr4rust::tid!{ConstDeclContextExt<'a>}

impl<'input> ConstDeclContextExt<'input>{
	fn new(parent: Option<Rc<dyn Kind2ParserContext<'input> + 'input > >, invoking_state: i32) -> Rc<ConstDeclContextAll<'input>> {
		Rc::new(
			BaseParserRuleContext::new_parser_ctx(parent, invoking_state,ConstDeclContextExt{

				ph:PhantomData
			}),
		)
	}
}

pub trait ConstDeclContextAttrs<'input>: Kind2ParserContext<'input> + BorrowMut<ConstDeclContextExt<'input>>{

fn constDef_all(&self) ->  Vec<Rc<ConstDefContextAll<'input>>> where Self:Sized{
	self.children_of_type()
}
fn constDef(&self, i: usize) -> Option<Rc<ConstDefContextAll<'input>>> where Self:Sized{
	self.child_of_type(i)
}

}

impl<'input> ConstDeclContextAttrs<'input> for ConstDeclContext<'input>{}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	pub fn constDecl(&mut self,)
	-> Result<Rc<ConstDeclContextAll<'input>>,ANTLRError> {
		let mut recog = self;
		let _parentctx = recog.ctx.take();
		let mut _localctx = ConstDeclContextExt::new(_parentctx.clone(), recog.base.get_state());
        recog.base.enter_rule(_localctx.clone(), 10, RULE_constDecl);
        let mut _localctx: Rc<ConstDeclContextAll> = _localctx;
		let mut _la: i32 = -1;
		let result: Result<(), ANTLRError> = (|| {

			//recog.base.enter_outer_alt(_localctx.clone(), 1)?;
			recog.base.enter_outer_alt(None, 1)?;
			{
			recog.base.set_state(70);
			recog.base.match_token(Kind2_T__3,&mut recog.err_handler)?;

			recog.base.set_state(74); 
			recog.err_handler.sync(&mut recog.base)?;
			_la = recog.base.input.la(1);
			loop {
				{
				{
				/*InvokeRule constDef*/
				recog.base.set_state(71);
				recog.constDef()?;

				recog.base.set_state(72);
				recog.base.match_token(Kind2_T__1,&mut recog.err_handler)?;

				}
				}
				recog.base.set_state(76); 
				recog.err_handler.sync(&mut recog.base)?;
				_la = recog.base.input.la(1);
				if !(_la==Kind2_IDENT) {break}
			}
			}
			Ok(())
		})();
		match result {
		Ok(_)=>{},
        Err(e @ ANTLRError::FallThrough(_)) => return Err(e),
		Err(ref re) => {
				//_localctx.exception = re;
				recog.err_handler.report_error(&mut recog.base, re);
				recog.err_handler.recover(&mut recog.base, re)?;
			}
		}
		recog.base.exit_rule()?;

		Ok(_localctx)
	}
}
//------------------- constDef ----------------
pub type ConstDefContextAll<'input> = ConstDefContext<'input>;


pub type ConstDefContext<'input> = BaseParserRuleContext<'input,ConstDefContextExt<'input>>;

#[derive(Clone)]
pub struct ConstDefContextExt<'input>{
ph:PhantomData<&'input str>
}

impl<'input> Kind2ParserContext<'input> for ConstDefContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for ConstDefContext<'input>{
		fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.enter_every_rule(self)?;
			listener.enter_constDef(self);
			Ok(())
		}fn exit(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.exit_constDef(self);
			listener.exit_every_rule(self)?;
			Ok(())
		}
}

impl<'input> CustomRuleContext<'input> for ConstDefContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_constDef }
	//fn type_rule_index() -> usize where Self: Sized { RULE_constDef }
}
antlr4rust::tid!{ConstDefContextExt<'a>}

impl<'input> ConstDefContextExt<'input>{
	fn new(parent: Option<Rc<dyn Kind2ParserContext<'input> + 'input > >, invoking_state: i32) -> Rc<ConstDefContextAll<'input>> {
		Rc::new(
			BaseParserRuleContext::new_parser_ctx(parent, invoking_state,ConstDefContextExt{

				ph:PhantomData
			}),
		)
	}
}

pub trait ConstDefContextAttrs<'input>: Kind2ParserContext<'input> + BorrowMut<ConstDefContextExt<'input>>{

/// Retrieves all `TerminalNode`s corresponding to token IDENT in current rule
fn IDENT_all(&self) -> Vec<Rc<TerminalNode<'input,Kind2ParserContextType>>>  where Self:Sized{
	self.children_of_type()
}
/// Retrieves 'i's TerminalNode corresponding to token IDENT, starting from 0.
/// Returns `None` if number of children corresponding to token IDENT is less or equal than `i`.
fn IDENT(&self, i: usize) -> Option<Rc<TerminalNode<'input,Kind2ParserContextType>>> where Self:Sized{
	self.get_token(Kind2_IDENT, i)
}
fn typeName(&self) -> Option<Rc<TypeNameContextAll<'input>>> where Self:Sized{
	self.child_of_type(0)
}
fn expr(&self) -> Option<Rc<ExprContextAll<'input>>> where Self:Sized{
	self.child_of_type(0)
}

}

impl<'input> ConstDefContextAttrs<'input> for ConstDefContext<'input>{}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	pub fn constDef(&mut self,)
	-> Result<Rc<ConstDefContextAll<'input>>,ANTLRError> {
		let mut recog = self;
		let _parentctx = recog.ctx.take();
		let mut _localctx = ConstDefContextExt::new(_parentctx.clone(), recog.base.get_state());
        recog.base.enter_rule(_localctx.clone(), 12, RULE_constDef);
        let mut _localctx: Rc<ConstDefContextAll> = _localctx;
		let mut _la: i32 = -1;
		let result: Result<(), ANTLRError> = (|| {

			//recog.base.enter_outer_alt(_localctx.clone(), 1)?;
			recog.base.enter_outer_alt(None, 1)?;
			{
			recog.base.set_state(78);
			recog.base.match_token(Kind2_IDENT,&mut recog.err_handler)?;

			recog.base.set_state(83);
			recog.err_handler.sync(&mut recog.base)?;
			_la = recog.base.input.la(1);
			while _la==Kind2_T__4 {
				{
				{
				recog.base.set_state(79);
				recog.base.match_token(Kind2_T__4,&mut recog.err_handler)?;

				recog.base.set_state(80);
				recog.base.match_token(Kind2_IDENT,&mut recog.err_handler)?;

				}
				}
				recog.base.set_state(85);
				recog.err_handler.sync(&mut recog.base)?;
				_la = recog.base.input.la(1);
			}
			recog.base.set_state(88);
			recog.err_handler.sync(&mut recog.base)?;
			_la = recog.base.input.la(1);
			if _la==Kind2_T__5 {
				{
				recog.base.set_state(86);
				recog.base.match_token(Kind2_T__5,&mut recog.err_handler)?;

				/*InvokeRule typeName*/
				recog.base.set_state(87);
				recog.typeName()?;

				}
			}

			recog.base.set_state(92);
			recog.err_handler.sync(&mut recog.base)?;
			_la = recog.base.input.la(1);
			if _la==Kind2_T__6 {
				{
				recog.base.set_state(90);
				recog.base.match_token(Kind2_T__6,&mut recog.err_handler)?;

				/*InvokeRule expr*/
				recog.base.set_state(91);
				recog.expr_rec(0)?;

				}
			}

			}
			Ok(())
		})();
		match result {
		Ok(_)=>{},
        Err(e @ ANTLRError::FallThrough(_)) => return Err(e),
		Err(ref re) => {
				//_localctx.exception = re;
				recog.err_handler.report_error(&mut recog.base, re);
				recog.err_handler.recover(&mut recog.base, re)?;
			}
		}
		recog.base.exit_rule()?;

		Ok(_localctx)
	}
}
//------------------- typeDecl ----------------
pub type TypeDeclContextAll<'input> = TypeDeclContext<'input>;


pub type TypeDeclContext<'input> = BaseParserRuleContext<'input,TypeDeclContextExt<'input>>;

#[derive(Clone)]
pub struct TypeDeclContextExt<'input>{
ph:PhantomData<&'input str>
}

impl<'input> Kind2ParserContext<'input> for TypeDeclContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for TypeDeclContext<'input>{
		fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.enter_every_rule(self)?;
			listener.enter_typeDecl(self);
			Ok(())
		}fn exit(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.exit_typeDecl(self);
			listener.exit_every_rule(self)?;
			Ok(())
		}
}

impl<'input> CustomRuleContext<'input> for TypeDeclContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_typeDecl }
	//fn type_rule_index() -> usize where Self: Sized { RULE_typeDecl }
}
antlr4rust::tid!{TypeDeclContextExt<'a>}

impl<'input> TypeDeclContextExt<'input>{
	fn new(parent: Option<Rc<dyn Kind2ParserContext<'input> + 'input > >, invoking_state: i32) -> Rc<TypeDeclContextAll<'input>> {
		Rc::new(
			BaseParserRuleContext::new_parser_ctx(parent, invoking_state,TypeDeclContextExt{

				ph:PhantomData
			}),
		)
	}
}

pub trait TypeDeclContextAttrs<'input>: Kind2ParserContext<'input> + BorrowMut<TypeDeclContextExt<'input>>{

fn typeDef_all(&self) ->  Vec<Rc<TypeDefContextAll<'input>>> where Self:Sized{
	self.children_of_type()
}
fn typeDef(&self, i: usize) -> Option<Rc<TypeDefContextAll<'input>>> where Self:Sized{
	self.child_of_type(i)
}

}

impl<'input> TypeDeclContextAttrs<'input> for TypeDeclContext<'input>{}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	pub fn typeDecl(&mut self,)
	-> Result<Rc<TypeDeclContextAll<'input>>,ANTLRError> {
		let mut recog = self;
		let _parentctx = recog.ctx.take();
		let mut _localctx = TypeDeclContextExt::new(_parentctx.clone(), recog.base.get_state());
        recog.base.enter_rule(_localctx.clone(), 14, RULE_typeDecl);
        let mut _localctx: Rc<TypeDeclContextAll> = _localctx;
		let mut _la: i32 = -1;
		let result: Result<(), ANTLRError> = (|| {

			//recog.base.enter_outer_alt(_localctx.clone(), 1)?;
			recog.base.enter_outer_alt(None, 1)?;
			{
			recog.base.set_state(94);
			recog.base.match_token(Kind2_T__7,&mut recog.err_handler)?;

			recog.base.set_state(98); 
			recog.err_handler.sync(&mut recog.base)?;
			_la = recog.base.input.la(1);
			loop {
				{
				{
				/*InvokeRule typeDef*/
				recog.base.set_state(95);
				recog.typeDef()?;

				recog.base.set_state(96);
				recog.base.match_token(Kind2_T__1,&mut recog.err_handler)?;

				}
				}
				recog.base.set_state(100); 
				recog.err_handler.sync(&mut recog.base)?;
				_la = recog.base.input.la(1);
				if !(_la==Kind2_IDENT) {break}
			}
			}
			Ok(())
		})();
		match result {
		Ok(_)=>{},
        Err(e @ ANTLRError::FallThrough(_)) => return Err(e),
		Err(ref re) => {
				//_localctx.exception = re;
				recog.err_handler.report_error(&mut recog.base, re);
				recog.err_handler.recover(&mut recog.base, re)?;
			}
		}
		recog.base.exit_rule()?;

		Ok(_localctx)
	}
}
//------------------- typeDef ----------------
pub type TypeDefContextAll<'input> = TypeDefContext<'input>;


pub type TypeDefContext<'input> = BaseParserRuleContext<'input,TypeDefContextExt<'input>>;

#[derive(Clone)]
pub struct TypeDefContextExt<'input>{
ph:PhantomData<&'input str>
}

impl<'input> Kind2ParserContext<'input> for TypeDefContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for TypeDefContext<'input>{
		fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.enter_every_rule(self)?;
			listener.enter_typeDef(self);
			Ok(())
		}fn exit(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.exit_typeDef(self);
			listener.exit_every_rule(self)?;
			Ok(())
		}
}

impl<'input> CustomRuleContext<'input> for TypeDefContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_typeDef }
	//fn type_rule_index() -> usize where Self: Sized { RULE_typeDef }
}
antlr4rust::tid!{TypeDefContextExt<'a>}

impl<'input> TypeDefContextExt<'input>{
	fn new(parent: Option<Rc<dyn Kind2ParserContext<'input> + 'input > >, invoking_state: i32) -> Rc<TypeDefContextAll<'input>> {
		Rc::new(
			BaseParserRuleContext::new_parser_ctx(parent, invoking_state,TypeDefContextExt{

				ph:PhantomData
			}),
		)
	}
}

pub trait TypeDefContextAttrs<'input>: Kind2ParserContext<'input> + BorrowMut<TypeDefContextExt<'input>>{

/// Retrieves all `TerminalNode`s corresponding to token IDENT in current rule
fn IDENT_all(&self) -> Vec<Rc<TerminalNode<'input,Kind2ParserContextType>>>  where Self:Sized{
	self.children_of_type()
}
/// Retrieves 'i's TerminalNode corresponding to token IDENT, starting from 0.
/// Returns `None` if number of children corresponding to token IDENT is less or equal than `i`.
fn IDENT(&self, i: usize) -> Option<Rc<TerminalNode<'input,Kind2ParserContextType>>> where Self:Sized{
	self.get_token(Kind2_IDENT, i)
}
fn typeName(&self) -> Option<Rc<TypeNameContextAll<'input>>> where Self:Sized{
	self.child_of_type(0)
}

}

impl<'input> TypeDefContextAttrs<'input> for TypeDefContext<'input>{}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	pub fn typeDef(&mut self,)
	-> Result<Rc<TypeDefContextAll<'input>>,ANTLRError> {
		let mut recog = self;
		let _parentctx = recog.ctx.take();
		let mut _localctx = TypeDefContextExt::new(_parentctx.clone(), recog.base.get_state());
        recog.base.enter_rule(_localctx.clone(), 16, RULE_typeDef);
        let mut _localctx: Rc<TypeDefContextAll> = _localctx;
		let mut _la: i32 = -1;
		let result: Result<(), ANTLRError> = (|| {

			//recog.base.enter_outer_alt(_localctx.clone(), 1)?;
			recog.base.enter_outer_alt(None, 1)?;
			{
			recog.base.set_state(102);
			recog.base.match_token(Kind2_IDENT,&mut recog.err_handler)?;

			recog.base.set_state(107);
			recog.err_handler.sync(&mut recog.base)?;
			_la = recog.base.input.la(1);
			while _la==Kind2_T__4 {
				{
				{
				recog.base.set_state(103);
				recog.base.match_token(Kind2_T__4,&mut recog.err_handler)?;

				recog.base.set_state(104);
				recog.base.match_token(Kind2_IDENT,&mut recog.err_handler)?;

				}
				}
				recog.base.set_state(109);
				recog.err_handler.sync(&mut recog.base)?;
				_la = recog.base.input.la(1);
			}
			recog.base.set_state(112);
			recog.err_handler.sync(&mut recog.base)?;
			_la = recog.base.input.la(1);
			if _la==Kind2_T__6 {
				{
				recog.base.set_state(110);
				recog.base.match_token(Kind2_T__6,&mut recog.err_handler)?;

				/*InvokeRule typeName*/
				recog.base.set_state(111);
				recog.typeName()?;

				}
			}

			}
			Ok(())
		})();
		match result {
		Ok(_)=>{},
        Err(e @ ANTLRError::FallThrough(_)) => return Err(e),
		Err(ref re) => {
				//_localctx.exception = re;
				recog.err_handler.report_error(&mut recog.base, re);
				recog.err_handler.recover(&mut recog.base, re)?;
			}
		}
		recog.base.exit_rule()?;

		Ok(_localctx)
	}
}
//------------------- nodeDecl ----------------
pub type NodeDeclContextAll<'input> = NodeDeclContext<'input>;


pub type NodeDeclContext<'input> = BaseParserRuleContext<'input,NodeDeclContextExt<'input>>;

#[derive(Clone)]
pub struct NodeDeclContextExt<'input>{
	pub kind: Option<TokenType<'input>>,
	pub name: Option<TokenType<'input>>,
	pub inputs: Option<Rc<ParamListContextAll<'input>>>,
	pub outputs: Option<Rc<ParamListContextAll<'input>>>,
ph:PhantomData<&'input str>
}

impl<'input> Kind2ParserContext<'input> for NodeDeclContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for NodeDeclContext<'input>{
		fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.enter_every_rule(self)?;
			listener.enter_nodeDecl(self);
			Ok(())
		}fn exit(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.exit_nodeDecl(self);
			listener.exit_every_rule(self)?;
			Ok(())
		}
}

impl<'input> CustomRuleContext<'input> for NodeDeclContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_nodeDecl }
	//fn type_rule_index() -> usize where Self: Sized { RULE_nodeDecl }
}
antlr4rust::tid!{NodeDeclContextExt<'a>}

impl<'input> NodeDeclContextExt<'input>{
	fn new(parent: Option<Rc<dyn Kind2ParserContext<'input> + 'input > >, invoking_state: i32) -> Rc<NodeDeclContextAll<'input>> {
		Rc::new(
			BaseParserRuleContext::new_parser_ctx(parent, invoking_state,NodeDeclContextExt{
				kind: None, name: None, 
				inputs: None, outputs: None, 

				ph:PhantomData
			}),
		)
	}
}

pub trait NodeDeclContextAttrs<'input>: Kind2ParserContext<'input> + BorrowMut<NodeDeclContextExt<'input>>{

/// Retrieves first TerminalNode corresponding to token IDENT
/// Returns `None` if there is no child corresponding to token IDENT
fn IDENT(&self) -> Option<Rc<TerminalNode<'input,Kind2ParserContextType>>> where Self:Sized{
	self.get_token(Kind2_IDENT, 0)
}
fn paramList_all(&self) ->  Vec<Rc<ParamListContextAll<'input>>> where Self:Sized{
	self.children_of_type()
}
fn paramList(&self, i: usize) -> Option<Rc<ParamListContextAll<'input>>> where Self:Sized{
	self.child_of_type(i)
}
fn localDecl_all(&self) ->  Vec<Rc<LocalDeclContextAll<'input>>> where Self:Sized{
	self.children_of_type()
}
fn localDecl(&self, i: usize) -> Option<Rc<LocalDeclContextAll<'input>>> where Self:Sized{
	self.child_of_type(i)
}
fn bodyItem_all(&self) ->  Vec<Rc<BodyItemContextAll<'input>>> where Self:Sized{
	self.children_of_type()
}
fn bodyItem(&self, i: usize) -> Option<Rc<BodyItemContextAll<'input>>> where Self:Sized{
	self.child_of_type(i)
}

}

impl<'input> NodeDeclContextAttrs<'input> for NodeDeclContext<'input>{}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	pub fn nodeDecl(&mut self,)
	-> Result<Rc<NodeDeclContextAll<'input>>,ANTLRError> {
		let mut recog = self;
		let _parentctx = recog.ctx.take();
		let mut _localctx = NodeDeclContextExt::new(_parentctx.clone(), recog.base.get_state());
        recog.base.enter_rule(_localctx.clone(), 18, RULE_nodeDecl);
        let mut _localctx: Rc<NodeDeclContextAll> = _localctx;
		let mut _la: i32 = -1;
		let result: Result<(), ANTLRError> = (|| {

			//recog.base.enter_outer_alt(_localctx.clone(), 1)?;
			recog.base.enter_outer_alt(None, 1)?;
			{
			recog.base.set_state(114);
			// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
			(unsafe { cast_mut::<NodeDeclContext >(&mut _localctx) }).kind = recog.base.input.lt(1).cloned();
			 
			_la = recog.base.input.la(1);
			if { !(_la==Kind2_T__8 || _la==Kind2_T__9) } {
				let tmp = recog.err_handler.recover_inline(&mut recog.base)?;
				// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
				(unsafe { cast_mut::<NodeDeclContext >(&mut _localctx) }).kind = Some(tmp.clone());
				  

			}
			else {
				if  recog.base.input.la(1)==TOKEN_EOF { recog.base.matched_eof = true };
				recog.err_handler.report_match(&mut recog.base);
				recog.base.consume(&mut recog.err_handler);
			}
			recog.base.set_state(115);
			let tmp = recog.base.match_token(Kind2_IDENT,&mut recog.err_handler)?;
			// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
			(unsafe { cast_mut::<NodeDeclContext >(&mut _localctx) }).name = Some(tmp.clone());
			  

			recog.base.set_state(116);
			recog.base.match_token(Kind2_T__10,&mut recog.err_handler)?;

			recog.base.set_state(118);
			recog.err_handler.sync(&mut recog.base)?;
			_la = recog.base.input.la(1);
			if _la==Kind2_IDENT {
				{
				/*InvokeRule paramList*/
				recog.base.set_state(117);
				let tmp = recog.paramList()?;
				// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
				(unsafe { cast_mut::<NodeDeclContext >(&mut _localctx) }).inputs = Some(tmp.clone());
				  

				}
			}

			recog.base.set_state(120);
			recog.base.match_token(Kind2_T__11,&mut recog.err_handler)?;

			recog.base.set_state(121);
			recog.base.match_token(Kind2_T__12,&mut recog.err_handler)?;

			recog.base.set_state(122);
			recog.base.match_token(Kind2_T__10,&mut recog.err_handler)?;

			/*InvokeRule paramList*/
			recog.base.set_state(123);
			let tmp = recog.paramList()?;
			// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
			(unsafe { cast_mut::<NodeDeclContext >(&mut _localctx) }).outputs = Some(tmp.clone());
			  

			recog.base.set_state(124);
			recog.base.match_token(Kind2_T__11,&mut recog.err_handler)?;

			recog.base.set_state(126);
			recog.err_handler.sync(&mut recog.base)?;
			_la = recog.base.input.la(1);
			if _la==Kind2_T__1 {
				{
				recog.base.set_state(125);
				recog.base.match_token(Kind2_T__1,&mut recog.err_handler)?;

				}
			}

			recog.base.set_state(131);
			recog.err_handler.sync(&mut recog.base)?;
			_la = recog.base.input.la(1);
			while _la==Kind2_T__3 || _la==Kind2_T__15 {
				{
				{
				/*InvokeRule localDecl*/
				recog.base.set_state(128);
				recog.localDecl()?;

				}
				}
				recog.base.set_state(133);
				recog.err_handler.sync(&mut recog.base)?;
				_la = recog.base.input.la(1);
			}
			recog.base.set_state(134);
			recog.base.match_token(Kind2_T__13,&mut recog.err_handler)?;

			recog.base.set_state(138);
			recog.err_handler.sync(&mut recog.base)?;
			_la = recog.base.input.la(1);
			while (((_la) & !0x3f) == 0 && ((1usize << _la) & 4196354) != 0) || _la==Kind2_PROPERTY || _la==Kind2_IDENT {
				{
				{
				/*InvokeRule bodyItem*/
				recog.base.set_state(135);
				recog.bodyItem()?;

				}
				}
				recog.base.set_state(140);
				recog.err_handler.sync(&mut recog.base)?;
				_la = recog.base.input.la(1);
			}
			recog.base.set_state(141);
			recog.base.match_token(Kind2_T__14,&mut recog.err_handler)?;

			recog.base.set_state(143);
			recog.err_handler.sync(&mut recog.base)?;
			_la = recog.base.input.la(1);
			if _la==Kind2_T__1 {
				{
				recog.base.set_state(142);
				recog.base.match_token(Kind2_T__1,&mut recog.err_handler)?;

				}
			}

			}
			Ok(())
		})();
		match result {
		Ok(_)=>{},
        Err(e @ ANTLRError::FallThrough(_)) => return Err(e),
		Err(ref re) => {
				//_localctx.exception = re;
				recog.err_handler.report_error(&mut recog.base, re);
				recog.err_handler.recover(&mut recog.base, re)?;
			}
		}
		recog.base.exit_rule()?;

		Ok(_localctx)
	}
}
//------------------- paramList ----------------
pub type ParamListContextAll<'input> = ParamListContext<'input>;


pub type ParamListContext<'input> = BaseParserRuleContext<'input,ParamListContextExt<'input>>;

#[derive(Clone)]
pub struct ParamListContextExt<'input>{
ph:PhantomData<&'input str>
}

impl<'input> Kind2ParserContext<'input> for ParamListContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for ParamListContext<'input>{
		fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.enter_every_rule(self)?;
			listener.enter_paramList(self);
			Ok(())
		}fn exit(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.exit_paramList(self);
			listener.exit_every_rule(self)?;
			Ok(())
		}
}

impl<'input> CustomRuleContext<'input> for ParamListContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_paramList }
	//fn type_rule_index() -> usize where Self: Sized { RULE_paramList }
}
antlr4rust::tid!{ParamListContextExt<'a>}

impl<'input> ParamListContextExt<'input>{
	fn new(parent: Option<Rc<dyn Kind2ParserContext<'input> + 'input > >, invoking_state: i32) -> Rc<ParamListContextAll<'input>> {
		Rc::new(
			BaseParserRuleContext::new_parser_ctx(parent, invoking_state,ParamListContextExt{

				ph:PhantomData
			}),
		)
	}
}

pub trait ParamListContextAttrs<'input>: Kind2ParserContext<'input> + BorrowMut<ParamListContextExt<'input>>{

fn paramGroup_all(&self) ->  Vec<Rc<ParamGroupContextAll<'input>>> where Self:Sized{
	self.children_of_type()
}
fn paramGroup(&self, i: usize) -> Option<Rc<ParamGroupContextAll<'input>>> where Self:Sized{
	self.child_of_type(i)
}

}

impl<'input> ParamListContextAttrs<'input> for ParamListContext<'input>{}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	pub fn paramList(&mut self,)
	-> Result<Rc<ParamListContextAll<'input>>,ANTLRError> {
		let mut recog = self;
		let _parentctx = recog.ctx.take();
		let mut _localctx = ParamListContextExt::new(_parentctx.clone(), recog.base.get_state());
        recog.base.enter_rule(_localctx.clone(), 20, RULE_paramList);
        let mut _localctx: Rc<ParamListContextAll> = _localctx;
		let mut _la: i32 = -1;
		let result: Result<(), ANTLRError> = (|| {

			let mut _alt: i32;
			//recog.base.enter_outer_alt(_localctx.clone(), 1)?;
			recog.base.enter_outer_alt(None, 1)?;
			{
			/*InvokeRule paramGroup*/
			recog.base.set_state(145);
			recog.paramGroup()?;

			recog.base.set_state(150);
			recog.err_handler.sync(&mut recog.base)?;
			_alt = recog.interpreter.adaptive_predict(18,&mut recog.base)?;
			while { _alt!=2 && _alt!=INVALID_ALT } {
				if _alt==1 {
					{
					{
					recog.base.set_state(146);
					recog.base.match_token(Kind2_T__1,&mut recog.err_handler)?;

					/*InvokeRule paramGroup*/
					recog.base.set_state(147);
					recog.paramGroup()?;

					}
					} 
				}
				recog.base.set_state(152);
				recog.err_handler.sync(&mut recog.base)?;
				_alt = recog.interpreter.adaptive_predict(18,&mut recog.base)?;
			}
			recog.base.set_state(154);
			recog.err_handler.sync(&mut recog.base)?;
			_la = recog.base.input.la(1);
			if _la==Kind2_T__1 {
				{
				recog.base.set_state(153);
				recog.base.match_token(Kind2_T__1,&mut recog.err_handler)?;

				}
			}

			}
			Ok(())
		})();
		match result {
		Ok(_)=>{},
        Err(e @ ANTLRError::FallThrough(_)) => return Err(e),
		Err(ref re) => {
				//_localctx.exception = re;
				recog.err_handler.report_error(&mut recog.base, re);
				recog.err_handler.recover(&mut recog.base, re)?;
			}
		}
		recog.base.exit_rule()?;

		Ok(_localctx)
	}
}
//------------------- paramGroup ----------------
pub type ParamGroupContextAll<'input> = ParamGroupContext<'input>;


pub type ParamGroupContext<'input> = BaseParserRuleContext<'input,ParamGroupContextExt<'input>>;

#[derive(Clone)]
pub struct ParamGroupContextExt<'input>{
ph:PhantomData<&'input str>
}

impl<'input> Kind2ParserContext<'input> for ParamGroupContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for ParamGroupContext<'input>{
		fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.enter_every_rule(self)?;
			listener.enter_paramGroup(self);
			Ok(())
		}fn exit(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.exit_paramGroup(self);
			listener.exit_every_rule(self)?;
			Ok(())
		}
}

impl<'input> CustomRuleContext<'input> for ParamGroupContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_paramGroup }
	//fn type_rule_index() -> usize where Self: Sized { RULE_paramGroup }
}
antlr4rust::tid!{ParamGroupContextExt<'a>}

impl<'input> ParamGroupContextExt<'input>{
	fn new(parent: Option<Rc<dyn Kind2ParserContext<'input> + 'input > >, invoking_state: i32) -> Rc<ParamGroupContextAll<'input>> {
		Rc::new(
			BaseParserRuleContext::new_parser_ctx(parent, invoking_state,ParamGroupContextExt{

				ph:PhantomData
			}),
		)
	}
}

pub trait ParamGroupContextAttrs<'input>: Kind2ParserContext<'input> + BorrowMut<ParamGroupContextExt<'input>>{

/// Retrieves all `TerminalNode`s corresponding to token IDENT in current rule
fn IDENT_all(&self) -> Vec<Rc<TerminalNode<'input,Kind2ParserContextType>>>  where Self:Sized{
	self.children_of_type()
}
/// Retrieves 'i's TerminalNode corresponding to token IDENT, starting from 0.
/// Returns `None` if number of children corresponding to token IDENT is less or equal than `i`.
fn IDENT(&self, i: usize) -> Option<Rc<TerminalNode<'input,Kind2ParserContextType>>> where Self:Sized{
	self.get_token(Kind2_IDENT, i)
}
fn typeName(&self) -> Option<Rc<TypeNameContextAll<'input>>> where Self:Sized{
	self.child_of_type(0)
}

}

impl<'input> ParamGroupContextAttrs<'input> for ParamGroupContext<'input>{}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	pub fn paramGroup(&mut self,)
	-> Result<Rc<ParamGroupContextAll<'input>>,ANTLRError> {
		let mut recog = self;
		let _parentctx = recog.ctx.take();
		let mut _localctx = ParamGroupContextExt::new(_parentctx.clone(), recog.base.get_state());
        recog.base.enter_rule(_localctx.clone(), 22, RULE_paramGroup);
        let mut _localctx: Rc<ParamGroupContextAll> = _localctx;
		let mut _la: i32 = -1;
		let result: Result<(), ANTLRError> = (|| {

			//recog.base.enter_outer_alt(_localctx.clone(), 1)?;
			recog.base.enter_outer_alt(None, 1)?;
			{
			recog.base.set_state(156);
			recog.base.match_token(Kind2_IDENT,&mut recog.err_handler)?;

			recog.base.set_state(161);
			recog.err_handler.sync(&mut recog.base)?;
			_la = recog.base.input.la(1);
			while _la==Kind2_T__4 {
				{
				{
				recog.base.set_state(157);
				recog.base.match_token(Kind2_T__4,&mut recog.err_handler)?;

				recog.base.set_state(158);
				recog.base.match_token(Kind2_IDENT,&mut recog.err_handler)?;

				}
				}
				recog.base.set_state(163);
				recog.err_handler.sync(&mut recog.base)?;
				_la = recog.base.input.la(1);
			}
			recog.base.set_state(164);
			recog.base.match_token(Kind2_T__5,&mut recog.err_handler)?;

			/*InvokeRule typeName*/
			recog.base.set_state(165);
			recog.typeName()?;

			}
			Ok(())
		})();
		match result {
		Ok(_)=>{},
        Err(e @ ANTLRError::FallThrough(_)) => return Err(e),
		Err(ref re) => {
				//_localctx.exception = re;
				recog.err_handler.report_error(&mut recog.base, re);
				recog.err_handler.recover(&mut recog.base, re)?;
			}
		}
		recog.base.exit_rule()?;

		Ok(_localctx)
	}
}
//------------------- localDecl ----------------
#[derive(Debug)]
pub enum LocalDeclContextAll<'input>{
	LocalConstsContext(LocalConstsContext<'input>),
	LocalVarsContext(LocalVarsContext<'input>),
Error(LocalDeclContext<'input>)
}
antlr4rust::tid!{LocalDeclContextAll<'a>}

impl<'input> antlr4rust::parser_rule_context::DerefSeal for LocalDeclContextAll<'input>{}

impl<'input> Kind2ParserContext<'input> for LocalDeclContextAll<'input>{}

impl<'input> Deref for LocalDeclContextAll<'input>{
	type Target = dyn LocalDeclContextAttrs<'input> + 'input;
	fn deref(&self) -> &Self::Target{
		use LocalDeclContextAll::*;
		match self{
			LocalConstsContext(inner) => inner,
			LocalVarsContext(inner) => inner,
Error(inner) => inner
		}
	}
}
impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for LocalDeclContextAll<'input>{
    fn enter(&self, listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> { self.deref().enter(listener) }
    fn exit(&self, listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> { self.deref().exit(listener) }
}



pub type LocalDeclContext<'input> = BaseParserRuleContext<'input,LocalDeclContextExt<'input>>;

#[derive(Clone)]
pub struct LocalDeclContextExt<'input>{
ph:PhantomData<&'input str>
}

impl<'input> Kind2ParserContext<'input> for LocalDeclContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for LocalDeclContext<'input>{
}

impl<'input> CustomRuleContext<'input> for LocalDeclContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_localDecl }
	//fn type_rule_index() -> usize where Self: Sized { RULE_localDecl }
}
antlr4rust::tid!{LocalDeclContextExt<'a>}

impl<'input> LocalDeclContextExt<'input>{
	fn new(parent: Option<Rc<dyn Kind2ParserContext<'input> + 'input > >, invoking_state: i32) -> Rc<LocalDeclContextAll<'input>> {
		Rc::new(
		LocalDeclContextAll::Error(
			BaseParserRuleContext::new_parser_ctx(parent, invoking_state,LocalDeclContextExt{

				ph:PhantomData
			}),
		)
		)
	}
}

pub trait LocalDeclContextAttrs<'input>: Kind2ParserContext<'input> + BorrowMut<LocalDeclContextExt<'input>>{


}

impl<'input> LocalDeclContextAttrs<'input> for LocalDeclContext<'input>{}

pub type LocalConstsContext<'input> = BaseParserRuleContext<'input,LocalConstsContextExt<'input>>;

pub trait LocalConstsContextAttrs<'input>: Kind2ParserContext<'input>{
	fn constDef_all(&self) ->  Vec<Rc<ConstDefContextAll<'input>>> where Self:Sized{
		self.children_of_type()
	}
	fn constDef(&self, i: usize) -> Option<Rc<ConstDefContextAll<'input>>> where Self:Sized{
		self.child_of_type(i)
	}
}

impl<'input> LocalConstsContextAttrs<'input> for LocalConstsContext<'input>{}

pub struct LocalConstsContextExt<'input>{
	base:LocalDeclContextExt<'input>,
	ph:PhantomData<&'input str>
}

antlr4rust::tid!{LocalConstsContextExt<'a>}

impl<'input> Kind2ParserContext<'input> for LocalConstsContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for LocalConstsContext<'input>{
	fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
		listener.enter_every_rule(self)?;
		listener.enter_localConsts(self);
		Ok(())
	}
}

impl<'input> CustomRuleContext<'input> for LocalConstsContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_localDecl }
	//fn type_rule_index() -> usize where Self: Sized { RULE_localDecl }
}

impl<'input> Borrow<LocalDeclContextExt<'input>> for LocalConstsContext<'input>{
	fn borrow(&self) -> &LocalDeclContextExt<'input> { &self.base }
}
impl<'input> BorrowMut<LocalDeclContextExt<'input>> for LocalConstsContext<'input>{
	fn borrow_mut(&mut self) -> &mut LocalDeclContextExt<'input> { &mut self.base }
}

impl<'input> LocalDeclContextAttrs<'input> for LocalConstsContext<'input> {}

impl<'input> LocalConstsContextExt<'input>{
	fn new(ctx: &dyn LocalDeclContextAttrs<'input>) -> Rc<LocalDeclContextAll<'input>>  {
		Rc::new(
			LocalDeclContextAll::LocalConstsContext(
				BaseParserRuleContext::copy_from(ctx,LocalConstsContextExt{
        			base: ctx.borrow().clone(),
        			ph:PhantomData
				})
			)
		)
	}
}

pub type LocalVarsContext<'input> = BaseParserRuleContext<'input,LocalVarsContextExt<'input>>;

pub trait LocalVarsContextAttrs<'input>: Kind2ParserContext<'input>{
	fn paramGroup_all(&self) ->  Vec<Rc<ParamGroupContextAll<'input>>> where Self:Sized{
		self.children_of_type()
	}
	fn paramGroup(&self, i: usize) -> Option<Rc<ParamGroupContextAll<'input>>> where Self:Sized{
		self.child_of_type(i)
	}
}

impl<'input> LocalVarsContextAttrs<'input> for LocalVarsContext<'input>{}

pub struct LocalVarsContextExt<'input>{
	base:LocalDeclContextExt<'input>,
	ph:PhantomData<&'input str>
}

antlr4rust::tid!{LocalVarsContextExt<'a>}

impl<'input> Kind2ParserContext<'input> for LocalVarsContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for LocalVarsContext<'input>{
	fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
		listener.enter_every_rule(self)?;
		listener.enter_localVars(self);
		Ok(())
	}
}

impl<'input> CustomRuleContext<'input> for LocalVarsContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_localDecl }
	//fn type_rule_index() -> usize where Self: Sized { RULE_localDecl }
}

impl<'input> Borrow<LocalDeclContextExt<'input>> for LocalVarsContext<'input>{
	fn borrow(&self) -> &LocalDeclContextExt<'input> { &self.base }
}
impl<'input> BorrowMut<LocalDeclContextExt<'input>> for LocalVarsContext<'input>{
	fn borrow_mut(&mut self) -> &mut LocalDeclContextExt<'input> { &mut self.base }
}

impl<'input> LocalDeclContextAttrs<'input> for LocalVarsContext<'input> {}

impl<'input> LocalVarsContextExt<'input>{
	fn new(ctx: &dyn LocalDeclContextAttrs<'input>) -> Rc<LocalDeclContextAll<'input>>  {
		Rc::new(
			LocalDeclContextAll::LocalVarsContext(
				BaseParserRuleContext::copy_from(ctx,LocalVarsContextExt{
        			base: ctx.borrow().clone(),
        			ph:PhantomData
				})
			)
		)
	}
}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	pub fn localDecl(&mut self,)
	-> Result<Rc<LocalDeclContextAll<'input>>,ANTLRError> {
		let mut recog = self;
		let _parentctx = recog.ctx.take();
		let mut _localctx = LocalDeclContextExt::new(_parentctx.clone(), recog.base.get_state());
        recog.base.enter_rule(_localctx.clone(), 24, RULE_localDecl);
        let mut _localctx: Rc<LocalDeclContextAll> = _localctx;
		let mut _la: i32 = -1;
		let result: Result<(), ANTLRError> = (|| {

			recog.base.set_state(183);
			recog.err_handler.sync(&mut recog.base)?;
			match recog.base.input.la(1) {
			Kind2_T__15 
				=> {
					let tmp = LocalVarsContextExt::new(&**_localctx);
					recog.base.enter_outer_alt(Some(tmp.clone()), 1)?;
					_localctx = tmp;
					{
					recog.base.set_state(167);
					recog.base.match_token(Kind2_T__15,&mut recog.err_handler)?;

					recog.base.set_state(171); 
					recog.err_handler.sync(&mut recog.base)?;
					_la = recog.base.input.la(1);
					loop {
						{
						{
						/*InvokeRule paramGroup*/
						recog.base.set_state(168);
						recog.paramGroup()?;

						recog.base.set_state(169);
						recog.base.match_token(Kind2_T__1,&mut recog.err_handler)?;

						}
						}
						recog.base.set_state(173); 
						recog.err_handler.sync(&mut recog.base)?;
						_la = recog.base.input.la(1);
						if !(_la==Kind2_IDENT) {break}
					}
					}
				}

			Kind2_T__3 
				=> {
					let tmp = LocalConstsContextExt::new(&**_localctx);
					recog.base.enter_outer_alt(Some(tmp.clone()), 2)?;
					_localctx = tmp;
					{
					recog.base.set_state(175);
					recog.base.match_token(Kind2_T__3,&mut recog.err_handler)?;

					recog.base.set_state(179); 
					recog.err_handler.sync(&mut recog.base)?;
					_la = recog.base.input.la(1);
					loop {
						{
						{
						/*InvokeRule constDef*/
						recog.base.set_state(176);
						recog.constDef()?;

						recog.base.set_state(177);
						recog.base.match_token(Kind2_T__1,&mut recog.err_handler)?;

						}
						}
						recog.base.set_state(181); 
						recog.err_handler.sync(&mut recog.base)?;
						_la = recog.base.input.la(1);
						if !(_la==Kind2_IDENT) {break}
					}
					}
				}

				_ => Err(ANTLRError::NoAltError(NoViableAltError::new(&mut recog.base)))?
			}
			Ok(())
		})();
		match result {
		Ok(_)=>{},
        Err(e @ ANTLRError::FallThrough(_)) => return Err(e),
		Err(ref re) => {
				//_localctx.exception = re;
				recog.err_handler.report_error(&mut recog.base, re);
				recog.err_handler.recover(&mut recog.base, re)?;
			}
		}
		recog.base.exit_rule()?;

		Ok(_localctx)
	}
}
//------------------- typeName ----------------
pub type TypeNameContextAll<'input> = TypeNameContext<'input>;


pub type TypeNameContext<'input> = BaseParserRuleContext<'input,TypeNameContextExt<'input>>;

#[derive(Clone)]
pub struct TypeNameContextExt<'input>{
ph:PhantomData<&'input str>
}

impl<'input> Kind2ParserContext<'input> for TypeNameContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for TypeNameContext<'input>{
		fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.enter_every_rule(self)?;
			listener.enter_typeName(self);
			Ok(())
		}fn exit(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.exit_typeName(self);
			listener.exit_every_rule(self)?;
			Ok(())
		}
}

impl<'input> CustomRuleContext<'input> for TypeNameContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_typeName }
	//fn type_rule_index() -> usize where Self: Sized { RULE_typeName }
}
antlr4rust::tid!{TypeNameContextExt<'a>}

impl<'input> TypeNameContextExt<'input>{
	fn new(parent: Option<Rc<dyn Kind2ParserContext<'input> + 'input > >, invoking_state: i32) -> Rc<TypeNameContextAll<'input>> {
		Rc::new(
			BaseParserRuleContext::new_parser_ctx(parent, invoking_state,TypeNameContextExt{

				ph:PhantomData
			}),
		)
	}
}

pub trait TypeNameContextAttrs<'input>: Kind2ParserContext<'input> + BorrowMut<TypeNameContextExt<'input>>{

/// Retrieves first TerminalNode corresponding to token IDENT
/// Returns `None` if there is no child corresponding to token IDENT
fn IDENT(&self) -> Option<Rc<TerminalNode<'input,Kind2ParserContextType>>> where Self:Sized{
	self.get_token(Kind2_IDENT, 0)
}

}

impl<'input> TypeNameContextAttrs<'input> for TypeNameContext<'input>{}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	pub fn typeName(&mut self,)
	-> Result<Rc<TypeNameContextAll<'input>>,ANTLRError> {
		let mut recog = self;
		let _parentctx = recog.ctx.take();
		let mut _localctx = TypeNameContextExt::new(_parentctx.clone(), recog.base.get_state());
        recog.base.enter_rule(_localctx.clone(), 26, RULE_typeName);
        let mut _localctx: Rc<TypeNameContextAll> = _localctx;
		let mut _la: i32 = -1;
		let result: Result<(), ANTLRError> = (|| {

			//recog.base.enter_outer_alt(_localctx.clone(), 1)?;
			recog.base.enter_outer_alt(None, 1)?;
			{
			recog.base.set_state(185);
			_la = recog.base.input.la(1);
			if { !((((_la) & !0x3f) == 0 && ((1usize << _la) & 917504) != 0) || _la==Kind2_IDENT) } {
				recog.err_handler.recover_inline(&mut recog.base)?;

			}
			else {
				if  recog.base.input.la(1)==TOKEN_EOF { recog.base.matched_eof = true };
				recog.err_handler.report_match(&mut recog.base);
				recog.base.consume(&mut recog.err_handler);
			}
			}
			Ok(())
		})();
		match result {
		Ok(_)=>{},
        Err(e @ ANTLRError::FallThrough(_)) => return Err(e),
		Err(ref re) => {
				//_localctx.exception = re;
				recog.err_handler.report_error(&mut recog.base, re);
				recog.err_handler.recover(&mut recog.base, re)?;
			}
		}
		recog.base.exit_rule()?;

		Ok(_localctx)
	}
}
//------------------- equation ----------------
pub type EquationContextAll<'input> = EquationContext<'input>;


pub type EquationContext<'input> = BaseParserRuleContext<'input,EquationContextExt<'input>>;

#[derive(Clone)]
pub struct EquationContextExt<'input>{
	pub op: Option<TokenType<'input>>,
ph:PhantomData<&'input str>
}

impl<'input> Kind2ParserContext<'input> for EquationContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for EquationContext<'input>{
		fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.enter_every_rule(self)?;
			listener.enter_equation(self);
			Ok(())
		}fn exit(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.exit_equation(self);
			listener.exit_every_rule(self)?;
			Ok(())
		}
}

impl<'input> CustomRuleContext<'input> for EquationContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_equation }
	//fn type_rule_index() -> usize where Self: Sized { RULE_equation }
}
antlr4rust::tid!{EquationContextExt<'a>}

impl<'input> EquationContextExt<'input>{
	fn new(parent: Option<Rc<dyn Kind2ParserContext<'input> + 'input > >, invoking_state: i32) -> Rc<EquationContextAll<'input>> {
		Rc::new(
			BaseParserRuleContext::new_parser_ctx(parent, invoking_state,EquationContextExt{
				op: None, 

				ph:PhantomData
			}),
		)
	}
}

pub trait EquationContextAttrs<'input>: Kind2ParserContext<'input> + BorrowMut<EquationContextExt<'input>>{

fn lhs(&self) -> Option<Rc<LhsContextAll<'input>>> where Self:Sized{
	self.child_of_type(0)
}
fn expr(&self) -> Option<Rc<ExprContextAll<'input>>> where Self:Sized{
	self.child_of_type(0)
}

}

impl<'input> EquationContextAttrs<'input> for EquationContext<'input>{}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	pub fn equation(&mut self,)
	-> Result<Rc<EquationContextAll<'input>>,ANTLRError> {
		let mut recog = self;
		let _parentctx = recog.ctx.take();
		let mut _localctx = EquationContextExt::new(_parentctx.clone(), recog.base.get_state());
        recog.base.enter_rule(_localctx.clone(), 28, RULE_equation);
        let mut _localctx: Rc<EquationContextAll> = _localctx;
		let mut _la: i32 = -1;
		let result: Result<(), ANTLRError> = (|| {

			//recog.base.enter_outer_alt(_localctx.clone(), 1)?;
			recog.base.enter_outer_alt(None, 1)?;
			{
			/*InvokeRule lhs*/
			recog.base.set_state(187);
			recog.lhs()?;

			recog.base.set_state(188);
			// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
			(unsafe { cast_mut::<EquationContext >(&mut _localctx) }).op = recog.base.input.lt(1).cloned();
			 
			_la = recog.base.input.la(1);
			if { !((((_la) & !0x3f) == 0 && ((1usize << _la) & 3145856) != 0)) } {
				let tmp = recog.err_handler.recover_inline(&mut recog.base)?;
				// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
				(unsafe { cast_mut::<EquationContext >(&mut _localctx) }).op = Some(tmp.clone());
				  

			}
			else {
				if  recog.base.input.la(1)==TOKEN_EOF { recog.base.matched_eof = true };
				recog.err_handler.report_match(&mut recog.base);
				recog.base.consume(&mut recog.err_handler);
			}
			/*InvokeRule expr*/
			recog.base.set_state(189);
			recog.expr_rec(0)?;

			recog.base.set_state(190);
			recog.base.match_token(Kind2_T__1,&mut recog.err_handler)?;

			}
			Ok(())
		})();
		match result {
		Ok(_)=>{},
        Err(e @ ANTLRError::FallThrough(_)) => return Err(e),
		Err(ref re) => {
				//_localctx.exception = re;
				recog.err_handler.report_error(&mut recog.base, re);
				recog.err_handler.recover(&mut recog.base, re)?;
			}
		}
		recog.base.exit_rule()?;

		Ok(_localctx)
	}
}
//------------------- lhs ----------------
pub type LhsContextAll<'input> = LhsContext<'input>;


pub type LhsContext<'input> = BaseParserRuleContext<'input,LhsContextExt<'input>>;

#[derive(Clone)]
pub struct LhsContextExt<'input>{
ph:PhantomData<&'input str>
}

impl<'input> Kind2ParserContext<'input> for LhsContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for LhsContext<'input>{
		fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.enter_every_rule(self)?;
			listener.enter_lhs(self);
			Ok(())
		}fn exit(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.exit_lhs(self);
			listener.exit_every_rule(self)?;
			Ok(())
		}
}

impl<'input> CustomRuleContext<'input> for LhsContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_lhs }
	//fn type_rule_index() -> usize where Self: Sized { RULE_lhs }
}
antlr4rust::tid!{LhsContextExt<'a>}

impl<'input> LhsContextExt<'input>{
	fn new(parent: Option<Rc<dyn Kind2ParserContext<'input> + 'input > >, invoking_state: i32) -> Rc<LhsContextAll<'input>> {
		Rc::new(
			BaseParserRuleContext::new_parser_ctx(parent, invoking_state,LhsContextExt{

				ph:PhantomData
			}),
		)
	}
}

pub trait LhsContextAttrs<'input>: Kind2ParserContext<'input> + BorrowMut<LhsContextExt<'input>>{

/// Retrieves all `TerminalNode`s corresponding to token IDENT in current rule
fn IDENT_all(&self) -> Vec<Rc<TerminalNode<'input,Kind2ParserContextType>>>  where Self:Sized{
	self.children_of_type()
}
/// Retrieves 'i's TerminalNode corresponding to token IDENT, starting from 0.
/// Returns `None` if number of children corresponding to token IDENT is less or equal than `i`.
fn IDENT(&self, i: usize) -> Option<Rc<TerminalNode<'input,Kind2ParserContextType>>> where Self:Sized{
	self.get_token(Kind2_IDENT, i)
}

}

impl<'input> LhsContextAttrs<'input> for LhsContext<'input>{}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	pub fn lhs(&mut self,)
	-> Result<Rc<LhsContextAll<'input>>,ANTLRError> {
		let mut recog = self;
		let _parentctx = recog.ctx.take();
		let mut _localctx = LhsContextExt::new(_parentctx.clone(), recog.base.get_state());
        recog.base.enter_rule(_localctx.clone(), 30, RULE_lhs);
        let mut _localctx: Rc<LhsContextAll> = _localctx;
		let mut _la: i32 = -1;
		let result: Result<(), ANTLRError> = (|| {

			recog.base.set_state(210);
			recog.err_handler.sync(&mut recog.base)?;
			match recog.base.input.la(1) {
			Kind2_IDENT 
				=> {
					//recog.base.enter_outer_alt(_localctx.clone(), 1)?;
					recog.base.enter_outer_alt(None, 1)?;
					{
					recog.base.set_state(192);
					recog.base.match_token(Kind2_IDENT,&mut recog.err_handler)?;

					recog.base.set_state(197);
					recog.err_handler.sync(&mut recog.base)?;
					_la = recog.base.input.la(1);
					while _la==Kind2_T__4 {
						{
						{
						recog.base.set_state(193);
						recog.base.match_token(Kind2_T__4,&mut recog.err_handler)?;

						recog.base.set_state(194);
						recog.base.match_token(Kind2_IDENT,&mut recog.err_handler)?;

						}
						}
						recog.base.set_state(199);
						recog.err_handler.sync(&mut recog.base)?;
						_la = recog.base.input.la(1);
					}
					}
				}

			Kind2_T__10 
				=> {
					//recog.base.enter_outer_alt(_localctx.clone(), 2)?;
					recog.base.enter_outer_alt(None, 2)?;
					{
					recog.base.set_state(200);
					recog.base.match_token(Kind2_T__10,&mut recog.err_handler)?;

					recog.base.set_state(201);
					recog.base.match_token(Kind2_IDENT,&mut recog.err_handler)?;

					recog.base.set_state(206);
					recog.err_handler.sync(&mut recog.base)?;
					_la = recog.base.input.la(1);
					while _la==Kind2_T__4 {
						{
						{
						recog.base.set_state(202);
						recog.base.match_token(Kind2_T__4,&mut recog.err_handler)?;

						recog.base.set_state(203);
						recog.base.match_token(Kind2_IDENT,&mut recog.err_handler)?;

						}
						}
						recog.base.set_state(208);
						recog.err_handler.sync(&mut recog.base)?;
						_la = recog.base.input.la(1);
					}
					recog.base.set_state(209);
					recog.base.match_token(Kind2_T__11,&mut recog.err_handler)?;

					}
				}

				_ => Err(ANTLRError::NoAltError(NoViableAltError::new(&mut recog.base)))?
			}
			Ok(())
		})();
		match result {
		Ok(_)=>{},
        Err(e @ ANTLRError::FallThrough(_)) => return Err(e),
		Err(ref re) => {
				//_localctx.exception = re;
				recog.err_handler.report_error(&mut recog.base, re);
				recog.err_handler.recover(&mut recog.base, re)?;
			}
		}
		recog.base.exit_rule()?;

		Ok(_localctx)
	}
}
//------------------- assertion ----------------
pub type AssertionContextAll<'input> = AssertionContext<'input>;


pub type AssertionContext<'input> = BaseParserRuleContext<'input,AssertionContextExt<'input>>;

#[derive(Clone)]
pub struct AssertionContextExt<'input>{
ph:PhantomData<&'input str>
}

impl<'input> Kind2ParserContext<'input> for AssertionContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for AssertionContext<'input>{
		fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.enter_every_rule(self)?;
			listener.enter_assertion(self);
			Ok(())
		}fn exit(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
			listener.exit_assertion(self);
			listener.exit_every_rule(self)?;
			Ok(())
		}
}

impl<'input> CustomRuleContext<'input> for AssertionContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_assertion }
	//fn type_rule_index() -> usize where Self: Sized { RULE_assertion }
}
antlr4rust::tid!{AssertionContextExt<'a>}

impl<'input> AssertionContextExt<'input>{
	fn new(parent: Option<Rc<dyn Kind2ParserContext<'input> + 'input > >, invoking_state: i32) -> Rc<AssertionContextAll<'input>> {
		Rc::new(
			BaseParserRuleContext::new_parser_ctx(parent, invoking_state,AssertionContextExt{

				ph:PhantomData
			}),
		)
	}
}

pub trait AssertionContextAttrs<'input>: Kind2ParserContext<'input> + BorrowMut<AssertionContextExt<'input>>{

fn expr(&self) -> Option<Rc<ExprContextAll<'input>>> where Self:Sized{
	self.child_of_type(0)
}

}

impl<'input> AssertionContextAttrs<'input> for AssertionContext<'input>{}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	pub fn assertion(&mut self,)
	-> Result<Rc<AssertionContextAll<'input>>,ANTLRError> {
		let mut recog = self;
		let _parentctx = recog.ctx.take();
		let mut _localctx = AssertionContextExt::new(_parentctx.clone(), recog.base.get_state());
        recog.base.enter_rule(_localctx.clone(), 32, RULE_assertion);
        let mut _localctx: Rc<AssertionContextAll> = _localctx;
		let result: Result<(), ANTLRError> = (|| {

			//recog.base.enter_outer_alt(_localctx.clone(), 1)?;
			recog.base.enter_outer_alt(None, 1)?;
			{
			recog.base.set_state(212);
			recog.base.match_token(Kind2_T__21,&mut recog.err_handler)?;

			/*InvokeRule expr*/
			recog.base.set_state(213);
			recog.expr_rec(0)?;

			recog.base.set_state(214);
			recog.base.match_token(Kind2_T__1,&mut recog.err_handler)?;

			}
			Ok(())
		})();
		match result {
		Ok(_)=>{},
        Err(e @ ANTLRError::FallThrough(_)) => return Err(e),
		Err(ref re) => {
				//_localctx.exception = re;
				recog.err_handler.report_error(&mut recog.base, re);
				recog.err_handler.recover(&mut recog.base, re)?;
			}
		}
		recog.base.exit_rule()?;

		Ok(_localctx)
	}
}
//------------------- expr ----------------
#[derive(Debug)]
pub enum ExprContextAll<'input>{
	CallContext(CallContext<'input>),
	ParenContext(ParenContext<'input>),
	BinaryContext(BinaryContext<'input>),
	NameContext(NameContext<'input>),
	UnaryContext(UnaryContext<'input>),
	IteContext(IteContext<'input>),
	LiteralContext(LiteralContext<'input>),
Error(ExprContext<'input>)
}
antlr4rust::tid!{ExprContextAll<'a>}

impl<'input> antlr4rust::parser_rule_context::DerefSeal for ExprContextAll<'input>{}

impl<'input> Kind2ParserContext<'input> for ExprContextAll<'input>{}

impl<'input> Deref for ExprContextAll<'input>{
	type Target = dyn ExprContextAttrs<'input> + 'input;
	fn deref(&self) -> &Self::Target{
		use ExprContextAll::*;
		match self{
			CallContext(inner) => inner,
			ParenContext(inner) => inner,
			BinaryContext(inner) => inner,
			NameContext(inner) => inner,
			UnaryContext(inner) => inner,
			IteContext(inner) => inner,
			LiteralContext(inner) => inner,
Error(inner) => inner
		}
	}
}
impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for ExprContextAll<'input>{
    fn enter(&self, listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> { self.deref().enter(listener) }
    fn exit(&self, listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> { self.deref().exit(listener) }
}



pub type ExprContext<'input> = BaseParserRuleContext<'input,ExprContextExt<'input>>;

#[derive(Clone)]
pub struct ExprContextExt<'input>{
ph:PhantomData<&'input str>
}

impl<'input> Kind2ParserContext<'input> for ExprContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for ExprContext<'input>{
}

impl<'input> CustomRuleContext<'input> for ExprContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_expr }
	//fn type_rule_index() -> usize where Self: Sized { RULE_expr }
}
antlr4rust::tid!{ExprContextExt<'a>}

impl<'input> ExprContextExt<'input>{
	fn new(parent: Option<Rc<dyn Kind2ParserContext<'input> + 'input > >, invoking_state: i32) -> Rc<ExprContextAll<'input>> {
		Rc::new(
		ExprContextAll::Error(
			BaseParserRuleContext::new_parser_ctx(parent, invoking_state,ExprContextExt{

				ph:PhantomData
			}),
		)
		)
	}
}

pub trait ExprContextAttrs<'input>: Kind2ParserContext<'input> + BorrowMut<ExprContextExt<'input>>{


}

impl<'input> ExprContextAttrs<'input> for ExprContext<'input>{}

pub type CallContext<'input> = BaseParserRuleContext<'input,CallContextExt<'input>>;

pub trait CallContextAttrs<'input>: Kind2ParserContext<'input>{
	/// Retrieves first TerminalNode corresponding to token IDENT
	/// Returns `None` if there is no child corresponding to token IDENT
	fn IDENT(&self) -> Option<Rc<TerminalNode<'input,Kind2ParserContextType>>> where Self:Sized{
		self.get_token(Kind2_IDENT, 0)
	}
	fn expr_all(&self) ->  Vec<Rc<ExprContextAll<'input>>> where Self:Sized{
		self.children_of_type()
	}
	fn expr(&self, i: usize) -> Option<Rc<ExprContextAll<'input>>> where Self:Sized{
		self.child_of_type(i)
	}
}

impl<'input> CallContextAttrs<'input> for CallContext<'input>{}

pub struct CallContextExt<'input>{
	base:ExprContextExt<'input>,
	pub callee: Option<TokenType<'input>>,
	ph:PhantomData<&'input str>
}

antlr4rust::tid!{CallContextExt<'a>}

impl<'input> Kind2ParserContext<'input> for CallContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for CallContext<'input>{
	fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
		listener.enter_every_rule(self)?;
		listener.enter_call(self);
		Ok(())
	}
}

impl<'input> CustomRuleContext<'input> for CallContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_expr }
	//fn type_rule_index() -> usize where Self: Sized { RULE_expr }
}

impl<'input> Borrow<ExprContextExt<'input>> for CallContext<'input>{
	fn borrow(&self) -> &ExprContextExt<'input> { &self.base }
}
impl<'input> BorrowMut<ExprContextExt<'input>> for CallContext<'input>{
	fn borrow_mut(&mut self) -> &mut ExprContextExt<'input> { &mut self.base }
}

impl<'input> ExprContextAttrs<'input> for CallContext<'input> {}

impl<'input> CallContextExt<'input>{
	fn new(ctx: &dyn ExprContextAttrs<'input>) -> Rc<ExprContextAll<'input>>  {
		Rc::new(
			ExprContextAll::CallContext(
				BaseParserRuleContext::copy_from(ctx,CallContextExt{
					callee:None, 
        			base: ctx.borrow().clone(),
        			ph:PhantomData
				})
			)
		)
	}
}

pub type ParenContext<'input> = BaseParserRuleContext<'input,ParenContextExt<'input>>;

pub trait ParenContextAttrs<'input>: Kind2ParserContext<'input>{
	fn expr_all(&self) ->  Vec<Rc<ExprContextAll<'input>>> where Self:Sized{
		self.children_of_type()
	}
	fn expr(&self, i: usize) -> Option<Rc<ExprContextAll<'input>>> where Self:Sized{
		self.child_of_type(i)
	}
}

impl<'input> ParenContextAttrs<'input> for ParenContext<'input>{}

pub struct ParenContextExt<'input>{
	base:ExprContextExt<'input>,
	ph:PhantomData<&'input str>
}

antlr4rust::tid!{ParenContextExt<'a>}

impl<'input> Kind2ParserContext<'input> for ParenContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for ParenContext<'input>{
	fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
		listener.enter_every_rule(self)?;
		listener.enter_paren(self);
		Ok(())
	}
}

impl<'input> CustomRuleContext<'input> for ParenContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_expr }
	//fn type_rule_index() -> usize where Self: Sized { RULE_expr }
}

impl<'input> Borrow<ExprContextExt<'input>> for ParenContext<'input>{
	fn borrow(&self) -> &ExprContextExt<'input> { &self.base }
}
impl<'input> BorrowMut<ExprContextExt<'input>> for ParenContext<'input>{
	fn borrow_mut(&mut self) -> &mut ExprContextExt<'input> { &mut self.base }
}

impl<'input> ExprContextAttrs<'input> for ParenContext<'input> {}

impl<'input> ParenContextExt<'input>{
	fn new(ctx: &dyn ExprContextAttrs<'input>) -> Rc<ExprContextAll<'input>>  {
		Rc::new(
			ExprContextAll::ParenContext(
				BaseParserRuleContext::copy_from(ctx,ParenContextExt{
        			base: ctx.borrow().clone(),
        			ph:PhantomData
				})
			)
		)
	}
}

pub type BinaryContext<'input> = BaseParserRuleContext<'input,BinaryContextExt<'input>>;

pub trait BinaryContextAttrs<'input>: Kind2ParserContext<'input>{
	fn expr_all(&self) ->  Vec<Rc<ExprContextAll<'input>>> where Self:Sized{
		self.children_of_type()
	}
	fn expr(&self, i: usize) -> Option<Rc<ExprContextAll<'input>>> where Self:Sized{
		self.child_of_type(i)
	}
}

impl<'input> BinaryContextAttrs<'input> for BinaryContext<'input>{}

pub struct BinaryContextExt<'input>{
	base:ExprContextExt<'input>,
	pub op: Option<TokenType<'input>>,
	ph:PhantomData<&'input str>
}

antlr4rust::tid!{BinaryContextExt<'a>}

impl<'input> Kind2ParserContext<'input> for BinaryContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for BinaryContext<'input>{
	fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
		listener.enter_every_rule(self)?;
		listener.enter_binary(self);
		Ok(())
	}
}

impl<'input> CustomRuleContext<'input> for BinaryContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_expr }
	//fn type_rule_index() -> usize where Self: Sized { RULE_expr }
}

impl<'input> Borrow<ExprContextExt<'input>> for BinaryContext<'input>{
	fn borrow(&self) -> &ExprContextExt<'input> { &self.base }
}
impl<'input> BorrowMut<ExprContextExt<'input>> for BinaryContext<'input>{
	fn borrow_mut(&mut self) -> &mut ExprContextExt<'input> { &mut self.base }
}

impl<'input> ExprContextAttrs<'input> for BinaryContext<'input> {}

impl<'input> BinaryContextExt<'input>{
	fn new(ctx: &dyn ExprContextAttrs<'input>) -> Rc<ExprContextAll<'input>>  {
		Rc::new(
			ExprContextAll::BinaryContext(
				BaseParserRuleContext::copy_from(ctx,BinaryContextExt{
					op:None, 
        			base: ctx.borrow().clone(),
        			ph:PhantomData
				})
			)
		)
	}
}

pub type NameContext<'input> = BaseParserRuleContext<'input,NameContextExt<'input>>;

pub trait NameContextAttrs<'input>: Kind2ParserContext<'input>{
	/// Retrieves first TerminalNode corresponding to token IDENT
	/// Returns `None` if there is no child corresponding to token IDENT
	fn IDENT(&self) -> Option<Rc<TerminalNode<'input,Kind2ParserContextType>>> where Self:Sized{
		self.get_token(Kind2_IDENT, 0)
	}
}

impl<'input> NameContextAttrs<'input> for NameContext<'input>{}

pub struct NameContextExt<'input>{
	base:ExprContextExt<'input>,
	ph:PhantomData<&'input str>
}

antlr4rust::tid!{NameContextExt<'a>}

impl<'input> Kind2ParserContext<'input> for NameContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for NameContext<'input>{
	fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
		listener.enter_every_rule(self)?;
		listener.enter_name(self);
		Ok(())
	}
}

impl<'input> CustomRuleContext<'input> for NameContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_expr }
	//fn type_rule_index() -> usize where Self: Sized { RULE_expr }
}

impl<'input> Borrow<ExprContextExt<'input>> for NameContext<'input>{
	fn borrow(&self) -> &ExprContextExt<'input> { &self.base }
}
impl<'input> BorrowMut<ExprContextExt<'input>> for NameContext<'input>{
	fn borrow_mut(&mut self) -> &mut ExprContextExt<'input> { &mut self.base }
}

impl<'input> ExprContextAttrs<'input> for NameContext<'input> {}

impl<'input> NameContextExt<'input>{
	fn new(ctx: &dyn ExprContextAttrs<'input>) -> Rc<ExprContextAll<'input>>  {
		Rc::new(
			ExprContextAll::NameContext(
				BaseParserRuleContext::copy_from(ctx,NameContextExt{
        			base: ctx.borrow().clone(),
        			ph:PhantomData
				})
			)
		)
	}
}

pub type UnaryContext<'input> = BaseParserRuleContext<'input,UnaryContextExt<'input>>;

pub trait UnaryContextAttrs<'input>: Kind2ParserContext<'input>{
	fn expr(&self) -> Option<Rc<ExprContextAll<'input>>> where Self:Sized{
		self.child_of_type(0)
	}
}

impl<'input> UnaryContextAttrs<'input> for UnaryContext<'input>{}

pub struct UnaryContextExt<'input>{
	base:ExprContextExt<'input>,
	pub op: Option<TokenType<'input>>,
	ph:PhantomData<&'input str>
}

antlr4rust::tid!{UnaryContextExt<'a>}

impl<'input> Kind2ParserContext<'input> for UnaryContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for UnaryContext<'input>{
	fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
		listener.enter_every_rule(self)?;
		listener.enter_unary(self);
		Ok(())
	}
}

impl<'input> CustomRuleContext<'input> for UnaryContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_expr }
	//fn type_rule_index() -> usize where Self: Sized { RULE_expr }
}

impl<'input> Borrow<ExprContextExt<'input>> for UnaryContext<'input>{
	fn borrow(&self) -> &ExprContextExt<'input> { &self.base }
}
impl<'input> BorrowMut<ExprContextExt<'input>> for UnaryContext<'input>{
	fn borrow_mut(&mut self) -> &mut ExprContextExt<'input> { &mut self.base }
}

impl<'input> ExprContextAttrs<'input> for UnaryContext<'input> {}

impl<'input> UnaryContextExt<'input>{
	fn new(ctx: &dyn ExprContextAttrs<'input>) -> Rc<ExprContextAll<'input>>  {
		Rc::new(
			ExprContextAll::UnaryContext(
				BaseParserRuleContext::copy_from(ctx,UnaryContextExt{
					op:None, 
        			base: ctx.borrow().clone(),
        			ph:PhantomData
				})
			)
		)
	}
}

pub type IteContext<'input> = BaseParserRuleContext<'input,IteContextExt<'input>>;

pub trait IteContextAttrs<'input>: Kind2ParserContext<'input>{
	fn expr_all(&self) ->  Vec<Rc<ExprContextAll<'input>>> where Self:Sized{
		self.children_of_type()
	}
	fn expr(&self, i: usize) -> Option<Rc<ExprContextAll<'input>>> where Self:Sized{
		self.child_of_type(i)
	}
}

impl<'input> IteContextAttrs<'input> for IteContext<'input>{}

pub struct IteContextExt<'input>{
	base:ExprContextExt<'input>,
	ph:PhantomData<&'input str>
}

antlr4rust::tid!{IteContextExt<'a>}

impl<'input> Kind2ParserContext<'input> for IteContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for IteContext<'input>{
	fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
		listener.enter_every_rule(self)?;
		listener.enter_ite(self);
		Ok(())
	}
}

impl<'input> CustomRuleContext<'input> for IteContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_expr }
	//fn type_rule_index() -> usize where Self: Sized { RULE_expr }
}

impl<'input> Borrow<ExprContextExt<'input>> for IteContext<'input>{
	fn borrow(&self) -> &ExprContextExt<'input> { &self.base }
}
impl<'input> BorrowMut<ExprContextExt<'input>> for IteContext<'input>{
	fn borrow_mut(&mut self) -> &mut ExprContextExt<'input> { &mut self.base }
}

impl<'input> ExprContextAttrs<'input> for IteContext<'input> {}

impl<'input> IteContextExt<'input>{
	fn new(ctx: &dyn ExprContextAttrs<'input>) -> Rc<ExprContextAll<'input>>  {
		Rc::new(
			ExprContextAll::IteContext(
				BaseParserRuleContext::copy_from(ctx,IteContextExt{
        			base: ctx.borrow().clone(),
        			ph:PhantomData
				})
			)
		)
	}
}

pub type LiteralContext<'input> = BaseParserRuleContext<'input,LiteralContextExt<'input>>;

pub trait LiteralContextAttrs<'input>: Kind2ParserContext<'input>{
	/// Retrieves first TerminalNode corresponding to token BOOL
	/// Returns `None` if there is no child corresponding to token BOOL
	fn BOOL(&self) -> Option<Rc<TerminalNode<'input,Kind2ParserContextType>>> where Self:Sized{
		self.get_token(Kind2_BOOL, 0)
	}
	/// Retrieves first TerminalNode corresponding to token INT
	/// Returns `None` if there is no child corresponding to token INT
	fn INT(&self) -> Option<Rc<TerminalNode<'input,Kind2ParserContextType>>> where Self:Sized{
		self.get_token(Kind2_INT, 0)
	}
	/// Retrieves first TerminalNode corresponding to token REAL
	/// Returns `None` if there is no child corresponding to token REAL
	fn REAL(&self) -> Option<Rc<TerminalNode<'input,Kind2ParserContextType>>> where Self:Sized{
		self.get_token(Kind2_REAL, 0)
	}
}

impl<'input> LiteralContextAttrs<'input> for LiteralContext<'input>{}

pub struct LiteralContextExt<'input>{
	base:ExprContextExt<'input>,
	pub value: Option<TokenType<'input>>,
	ph:PhantomData<&'input str>
}

antlr4rust::tid!{LiteralContextExt<'a>}

impl<'input> Kind2ParserContext<'input> for LiteralContext<'input>{}

impl<'input,'a> Listenable<dyn Kind2Listener<'input> + 'a> for LiteralContext<'input>{
	fn enter(&self,listener: &mut (dyn Kind2Listener<'input> + 'a)) -> Result<(), ANTLRError> {
		listener.enter_every_rule(self)?;
		listener.enter_literal(self);
		Ok(())
	}
}

impl<'input> CustomRuleContext<'input> for LiteralContextExt<'input>{
	type TF = LocalTokenFactory<'input>;
	type Ctx = Kind2ParserContextType;
	fn get_rule_index(&self) -> usize { RULE_expr }
	//fn type_rule_index() -> usize where Self: Sized { RULE_expr }
}

impl<'input> Borrow<ExprContextExt<'input>> for LiteralContext<'input>{
	fn borrow(&self) -> &ExprContextExt<'input> { &self.base }
}
impl<'input> BorrowMut<ExprContextExt<'input>> for LiteralContext<'input>{
	fn borrow_mut(&mut self) -> &mut ExprContextExt<'input> { &mut self.base }
}

impl<'input> ExprContextAttrs<'input> for LiteralContext<'input> {}

impl<'input> LiteralContextExt<'input>{
	fn new(ctx: &dyn ExprContextAttrs<'input>) -> Rc<ExprContextAll<'input>>  {
		Rc::new(
			ExprContextAll::LiteralContext(
				BaseParserRuleContext::copy_from(ctx,LiteralContextExt{
					value:None, 
        			base: ctx.borrow().clone(),
        			ph:PhantomData
				})
			)
		)
	}
}

impl<'input, I> Kind2Parser<'input, I>
where
    I: TokenStream<'input, TF = LocalTokenFactory<'input> > + TidAble<'input>,
{
	pub fn  expr(&mut self,)
	-> Result<Rc<ExprContextAll<'input>>,ANTLRError> {
		self.expr_rec(0)
	}

	fn expr_rec(&mut self, _p: i32)
	-> Result<Rc<ExprContextAll<'input>>,ANTLRError> {
		let recog = self;
		let _parentctx = recog.ctx.take();
		let _parentState = recog.base.get_state();
		let mut _localctx = ExprContextExt::new(_parentctx.clone(), recog.base.get_state());
		recog.base.enter_recursion_rule(_localctx.clone(), 34, RULE_expr, _p);
	    let mut _localctx: Rc<ExprContextAll> = _localctx;
        let mut _prevctx = _localctx.clone();
		let _startState = 34;
		let mut _la: i32 = -1;
		let result: Result<(), ANTLRError> = (|| {
			let mut _alt: i32;
			//recog.base.enter_outer_alt(_localctx.clone(), 1)?;
			recog.base.enter_outer_alt(None, 1)?;
			{
			recog.base.set_state(254);
			recog.err_handler.sync(&mut recog.base)?;
			match  recog.interpreter.adaptive_predict(30,&mut recog.base)? {
				1 =>{
					{
					let mut tmp = CallContextExt::new(&**_localctx);
					recog.ctx = Some(tmp.clone());
					_localctx = tmp;
					_prevctx = _localctx.clone();

					recog.base.set_state(217);
					let tmp = recog.base.match_token(Kind2_IDENT,&mut recog.err_handler)?;
					// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
					if let ExprContextAll::CallContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
					ctx.callee = Some(tmp.clone()); } else {unreachable!("cant cast");}  

					recog.base.set_state(218);
					recog.base.match_token(Kind2_T__10,&mut recog.err_handler)?;

					recog.base.set_state(227);
					recog.err_handler.sync(&mut recog.base)?;
					_la = recog.base.input.la(1);
					if (((_la) & !0x3f) == 0 && ((1usize << _la) & 2206992384) != 0) || ((((_la - 46)) & !0x3f) == 0 && ((1usize << (_la - 46)) & 481) != 0) {
						{
						/*InvokeRule expr*/
						recog.base.set_state(219);
						recog.expr_rec(0)?;

						recog.base.set_state(224);
						recog.err_handler.sync(&mut recog.base)?;
						_la = recog.base.input.la(1);
						while _la==Kind2_T__4 {
							{
							{
							recog.base.set_state(220);
							recog.base.match_token(Kind2_T__4,&mut recog.err_handler)?;

							/*InvokeRule expr*/
							recog.base.set_state(221);
							recog.expr_rec(0)?;

							}
							}
							recog.base.set_state(226);
							recog.err_handler.sync(&mut recog.base)?;
							_la = recog.base.input.la(1);
						}
						}
					}

					recog.base.set_state(229);
					recog.base.match_token(Kind2_T__11,&mut recog.err_handler)?;

					}
				}
			,
				2 =>{
					{
					let mut tmp = ParenContextExt::new(&**_localctx);
					recog.ctx = Some(tmp.clone());
					_localctx = tmp;
					_prevctx = _localctx.clone();
					recog.base.set_state(230);
					recog.base.match_token(Kind2_T__10,&mut recog.err_handler)?;

					/*InvokeRule expr*/
					recog.base.set_state(231);
					recog.expr_rec(0)?;

					recog.base.set_state(236);
					recog.err_handler.sync(&mut recog.base)?;
					_la = recog.base.input.la(1);
					while _la==Kind2_T__4 {
						{
						{
						recog.base.set_state(232);
						recog.base.match_token(Kind2_T__4,&mut recog.err_handler)?;

						/*InvokeRule expr*/
						recog.base.set_state(233);
						recog.expr_rec(0)?;

						}
						}
						recog.base.set_state(238);
						recog.err_handler.sync(&mut recog.base)?;
						_la = recog.base.input.la(1);
					}
					recog.base.set_state(239);
					recog.base.match_token(Kind2_T__11,&mut recog.err_handler)?;

					}
				}
			,
				3 =>{
					{
					let mut tmp = LiteralContextExt::new(&**_localctx);
					recog.ctx = Some(tmp.clone());
					_localctx = tmp;
					_prevctx = _localctx.clone();
					recog.base.set_state(241);
					// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
					if let ExprContextAll::LiteralContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
					ctx.value = recog.base.input.lt(1).cloned(); } else {unreachable!("cant cast");} 
					_la = recog.base.input.la(1);
					if { !(((((_la - 51)) & !0x3f) == 0 && ((1usize << (_la - 51)) & 13) != 0)) } {
						let tmp = recog.err_handler.recover_inline(&mut recog.base)?;
						// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
						if let ExprContextAll::LiteralContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
						ctx.value = Some(tmp.clone()); } else {unreachable!("cant cast");}  

					}
					else {
						if  recog.base.input.la(1)==TOKEN_EOF { recog.base.matched_eof = true };
						recog.err_handler.report_match(&mut recog.base);
						recog.base.consume(&mut recog.err_handler);
					}
					}
				}
			,
				4 =>{
					{
					let mut tmp = NameContextExt::new(&**_localctx);
					recog.ctx = Some(tmp.clone());
					_localctx = tmp;
					_prevctx = _localctx.clone();
					recog.base.set_state(242);
					recog.base.match_token(Kind2_IDENT,&mut recog.err_handler)?;

					}
				}
			,
				5 =>{
					{
					let mut tmp = UnaryContextExt::new(&**_localctx);
					recog.ctx = Some(tmp.clone());
					_localctx = tmp;
					_prevctx = _localctx.clone();
					recog.base.set_state(243);
					// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
					if let ExprContextAll::UnaryContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
					ctx.op = recog.base.input.lt(1).cloned(); } else {unreachable!("cant cast");} 
					_la = recog.base.input.la(1);
					if { !((((_la) & !0x3f) == 0 && ((1usize << _la) & 59506688) != 0)) } {
						let tmp = recog.err_handler.recover_inline(&mut recog.base)?;
						// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
						if let ExprContextAll::UnaryContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
						ctx.op = Some(tmp.clone()); } else {unreachable!("cant cast");}  

					}
					else {
						if  recog.base.input.la(1)==TOKEN_EOF { recog.base.matched_eof = true };
						recog.err_handler.report_match(&mut recog.base);
						recog.base.consume(&mut recog.err_handler);
					}
					/*InvokeRule expr*/
					recog.base.set_state(244);
					recog.expr_rec(11)?;

					}
				}
			,
				6 =>{
					{
					let mut tmp = UnaryContextExt::new(&**_localctx);
					recog.ctx = Some(tmp.clone());
					_localctx = tmp;
					_prevctx = _localctx.clone();
					recog.base.set_state(245);
					let tmp = recog.base.match_token(Kind2_T__30,&mut recog.err_handler)?;
					// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
					if let ExprContextAll::UnaryContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
					ctx.op = Some(tmp.clone()); } else {unreachable!("cant cast");}  

					/*InvokeRule expr*/
					recog.base.set_state(246);
					recog.expr_rec(8)?;

					}
				}
			,
				7 =>{
					{
					let mut tmp = IteContextExt::new(&**_localctx);
					recog.ctx = Some(tmp.clone());
					_localctx = tmp;
					_prevctx = _localctx.clone();
					recog.base.set_state(247);
					recog.base.match_token(Kind2_T__45,&mut recog.err_handler)?;

					/*InvokeRule expr*/
					recog.base.set_state(248);
					recog.expr_rec(0)?;

					recog.base.set_state(249);
					recog.base.match_token(Kind2_T__46,&mut recog.err_handler)?;

					/*InvokeRule expr*/
					recog.base.set_state(250);
					recog.expr_rec(0)?;

					recog.base.set_state(251);
					recog.base.match_token(Kind2_T__47,&mut recog.err_handler)?;

					/*InvokeRule expr*/
					recog.base.set_state(252);
					recog.expr_rec(1)?;

					}
				}

				_ => {}
			}
			let tmp = recog.input.lt(-1).cloned();
			recog.ctx.as_ref().unwrap().set_stop(tmp);
			recog.base.set_state(282);
			recog.err_handler.sync(&mut recog.base)?;
			_alt = recog.interpreter.adaptive_predict(32,&mut recog.base)?;
			while { _alt!=2 && _alt!=INVALID_ALT } {
				if _alt==1 {
					recog.trigger_exit_rule_event()?;
					_prevctx = _localctx.clone();
					{
					recog.base.set_state(280);
					recog.err_handler.sync(&mut recog.base)?;
					match  recog.interpreter.adaptive_predict(31,&mut recog.base)? {
						1 =>{
							{
							/*recRuleLabeledAltStartAction*/
							let mut tmp = BinaryContextExt::new(&**ExprContextExt::new(_parentctx.clone(), _parentState));
							recog.push_new_recursion_context(tmp.clone(), _startState, RULE_expr)?;
							_localctx = tmp;
							recog.base.set_state(256);
							if !({let _localctx = Some(_localctx.clone());
							recog.precpred(None, 10)}) {
								Err(FailedPredicateError::new(&mut recog.base, Some("recog.precpred(None, 10)".to_owned()), None))?;
							}
							recog.base.set_state(257);
							let tmp = recog.base.match_token(Kind2_T__25,&mut recog.err_handler)?;
							// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
							if let ExprContextAll::BinaryContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
							ctx.op = Some(tmp.clone()); } else {unreachable!("cant cast");}  

							/*InvokeRule expr*/
							recog.base.set_state(258);
							recog.expr_rec(10)?;

							}
						}
					,
						2 =>{
							{
							/*recRuleLabeledAltStartAction*/
							let mut tmp = BinaryContextExt::new(&**ExprContextExt::new(_parentctx.clone(), _parentState));
							recog.push_new_recursion_context(tmp.clone(), _startState, RULE_expr)?;
							_localctx = tmp;
							recog.base.set_state(259);
							if !({let _localctx = Some(_localctx.clone());
							recog.precpred(None, 9)}) {
								Err(FailedPredicateError::new(&mut recog.base, Some("recog.precpred(None, 9)".to_owned()), None))?;
							}
							recog.base.set_state(260);
							// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
							if let ExprContextAll::BinaryContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
							ctx.op = recog.base.input.lt(1).cloned(); } else {unreachable!("cant cast");} 
							_la = recog.base.input.la(1);
							if { !((((_la) & !0x3f) == 0 && ((1usize << _la) & 2013265920) != 0)) } {
								let tmp = recog.err_handler.recover_inline(&mut recog.base)?;
								// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
								if let ExprContextAll::BinaryContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
								ctx.op = Some(tmp.clone()); } else {unreachable!("cant cast");}  

							}
							else {
								if  recog.base.input.la(1)==TOKEN_EOF { recog.base.matched_eof = true };
								recog.err_handler.report_match(&mut recog.base);
								recog.base.consume(&mut recog.err_handler);
							}
							/*InvokeRule expr*/
							recog.base.set_state(261);
							recog.expr_rec(10)?;

							}
						}
					,
						3 =>{
							{
							/*recRuleLabeledAltStartAction*/
							let mut tmp = BinaryContextExt::new(&**ExprContextExt::new(_parentctx.clone(), _parentState));
							recog.push_new_recursion_context(tmp.clone(), _startState, RULE_expr)?;
							_localctx = tmp;
							recog.base.set_state(262);
							if !({let _localctx = Some(_localctx.clone());
							recog.precpred(None, 7)}) {
								Err(FailedPredicateError::new(&mut recog.base, Some("recog.precpred(None, 7)".to_owned()), None))?;
							}
							recog.base.set_state(263);
							// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
							if let ExprContextAll::BinaryContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
							ctx.op = recog.base.input.lt(1).cloned(); } else {unreachable!("cant cast");} 
							_la = recog.base.input.la(1);
							if { !(_la==Kind2_T__30 || _la==Kind2_T__31) } {
								let tmp = recog.err_handler.recover_inline(&mut recog.base)?;
								// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
								if let ExprContextAll::BinaryContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
								ctx.op = Some(tmp.clone()); } else {unreachable!("cant cast");}  

							}
							else {
								if  recog.base.input.la(1)==TOKEN_EOF { recog.base.matched_eof = true };
								recog.err_handler.report_match(&mut recog.base);
								recog.base.consume(&mut recog.err_handler);
							}
							/*InvokeRule expr*/
							recog.base.set_state(264);
							recog.expr_rec(8)?;

							}
						}
					,
						4 =>{
							{
							/*recRuleLabeledAltStartAction*/
							let mut tmp = BinaryContextExt::new(&**ExprContextExt::new(_parentctx.clone(), _parentState));
							recog.push_new_recursion_context(tmp.clone(), _startState, RULE_expr)?;
							_localctx = tmp;
							recog.base.set_state(265);
							if !({let _localctx = Some(_localctx.clone());
							recog.precpred(None, 6)}) {
								Err(FailedPredicateError::new(&mut recog.base, Some("recog.precpred(None, 6)".to_owned()), None))?;
							}
							recog.base.set_state(266);
							// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
							if let ExprContextAll::BinaryContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
							ctx.op = recog.base.input.lt(1).cloned(); } else {unreachable!("cant cast");} 
							_la = recog.base.input.la(1);
							if { !(((((_la - 7)) & !0x3f) == 0 && ((1usize << (_la - 7)) & 4227866625) != 0)) } {
								let tmp = recog.err_handler.recover_inline(&mut recog.base)?;
								// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
								if let ExprContextAll::BinaryContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
								ctx.op = Some(tmp.clone()); } else {unreachable!("cant cast");}  

							}
							else {
								if  recog.base.input.la(1)==TOKEN_EOF { recog.base.matched_eof = true };
								recog.err_handler.report_match(&mut recog.base);
								recog.base.consume(&mut recog.err_handler);
							}
							/*InvokeRule expr*/
							recog.base.set_state(267);
							recog.expr_rec(7)?;

							}
						}
					,
						5 =>{
							{
							/*recRuleLabeledAltStartAction*/
							let mut tmp = BinaryContextExt::new(&**ExprContextExt::new(_parentctx.clone(), _parentState));
							recog.push_new_recursion_context(tmp.clone(), _startState, RULE_expr)?;
							_localctx = tmp;
							recog.base.set_state(268);
							if !({let _localctx = Some(_localctx.clone());
							recog.precpred(None, 5)}) {
								Err(FailedPredicateError::new(&mut recog.base, Some("recog.precpred(None, 5)".to_owned()), None))?;
							}
							recog.base.set_state(269);
							// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
							if let ExprContextAll::BinaryContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
							ctx.op = recog.base.input.lt(1).cloned(); } else {unreachable!("cant cast");} 
							_la = recog.base.input.la(1);
							if { !(_la==Kind2_T__38 || _la==Kind2_T__39) } {
								let tmp = recog.err_handler.recover_inline(&mut recog.base)?;
								// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
								if let ExprContextAll::BinaryContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
								ctx.op = Some(tmp.clone()); } else {unreachable!("cant cast");}  

							}
							else {
								if  recog.base.input.la(1)==TOKEN_EOF { recog.base.matched_eof = true };
								recog.err_handler.report_match(&mut recog.base);
								recog.base.consume(&mut recog.err_handler);
							}
							/*InvokeRule expr*/
							recog.base.set_state(270);
							recog.expr_rec(6)?;

							}
						}
					,
						6 =>{
							{
							/*recRuleLabeledAltStartAction*/
							let mut tmp = BinaryContextExt::new(&**ExprContextExt::new(_parentctx.clone(), _parentState));
							recog.push_new_recursion_context(tmp.clone(), _startState, RULE_expr)?;
							_localctx = tmp;
							recog.base.set_state(271);
							if !({let _localctx = Some(_localctx.clone());
							recog.precpred(None, 4)}) {
								Err(FailedPredicateError::new(&mut recog.base, Some("recog.precpred(None, 4)".to_owned()), None))?;
							}
							recog.base.set_state(272);
							// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
							if let ExprContextAll::BinaryContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
							ctx.op = recog.base.input.lt(1).cloned(); } else {unreachable!("cant cast");} 
							_la = recog.base.input.la(1);
							if { !(((((_la - 41)) & !0x3f) == 0 && ((1usize << (_la - 41)) & 7) != 0)) } {
								let tmp = recog.err_handler.recover_inline(&mut recog.base)?;
								// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
								if let ExprContextAll::BinaryContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
								ctx.op = Some(tmp.clone()); } else {unreachable!("cant cast");}  

							}
							else {
								if  recog.base.input.la(1)==TOKEN_EOF { recog.base.matched_eof = true };
								recog.err_handler.report_match(&mut recog.base);
								recog.base.consume(&mut recog.err_handler);
							}
							/*InvokeRule expr*/
							recog.base.set_state(273);
							recog.expr_rec(5)?;

							}
						}
					,
						7 =>{
							{
							/*recRuleLabeledAltStartAction*/
							let mut tmp = BinaryContextExt::new(&**ExprContextExt::new(_parentctx.clone(), _parentState));
							recog.push_new_recursion_context(tmp.clone(), _startState, RULE_expr)?;
							_localctx = tmp;
							recog.base.set_state(274);
							if !({let _localctx = Some(_localctx.clone());
							recog.precpred(None, 3)}) {
								Err(FailedPredicateError::new(&mut recog.base, Some("recog.precpred(None, 3)".to_owned()), None))?;
							}
							recog.base.set_state(275);
							let tmp = recog.base.match_token(Kind2_T__43,&mut recog.err_handler)?;
							// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
							if let ExprContextAll::BinaryContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
							ctx.op = Some(tmp.clone()); } else {unreachable!("cant cast");}  

							/*InvokeRule expr*/
							recog.base.set_state(276);
							recog.expr_rec(3)?;

							}
						}
					,
						8 =>{
							{
							/*recRuleLabeledAltStartAction*/
							let mut tmp = BinaryContextExt::new(&**ExprContextExt::new(_parentctx.clone(), _parentState));
							recog.push_new_recursion_context(tmp.clone(), _startState, RULE_expr)?;
							_localctx = tmp;
							recog.base.set_state(277);
							if !({let _localctx = Some(_localctx.clone());
							recog.precpred(None, 2)}) {
								Err(FailedPredicateError::new(&mut recog.base, Some("recog.precpred(None, 2)".to_owned()), None))?;
							}
							recog.base.set_state(278);
							let tmp = recog.base.match_token(Kind2_T__44,&mut recog.err_handler)?;
							// SAFETY: the borrow only covers this one field access, during which no other handle to the context is dereferenced.
							if let ExprContextAll::BinaryContext(ctx) = unsafe { cast_mut::<ExprContextAll >(&mut _localctx) } {
							ctx.op = Some(tmp.clone()); } else {unreachable!("cant cast");}  

							/*InvokeRule expr*/
							recog.base.set_state(279);
							recog.expr_rec(2)?;

							}
						}

						_ => {}
					}
					} 
				}
				recog.base.set_state(284);
				recog.err_handler.sync(&mut recog.base)?;
				_alt = recog.interpreter.adaptive_predict(32,&mut recog.base)?;
			}
			}
			Ok(())
		})();
		match result {
		Ok(_) => {},
        Err(e @ ANTLRError::FallThrough(_)) => return Err(e),
		Err(ref re)=>{
			//_localctx.exception = re;
			recog.err_handler.report_error(&mut recog.base, re);
	        recog.err_handler.recover(&mut recog.base, re)?;}
		}
		recog.base.unroll_recursion_context(_parentctx)?;

		Ok(_localctx)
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
		4, 1, 57, 286, 2, 0, 7, 0, 2, 1, 7, 1, 2, 2, 7, 2, 2, 3, 7, 3, 2, 4, 7, 
		4, 2, 5, 7, 5, 2, 6, 7, 6, 2, 7, 7, 7, 2, 8, 7, 8, 2, 9, 7, 9, 2, 10, 
		7, 10, 2, 11, 7, 11, 2, 12, 7, 12, 2, 13, 7, 13, 2, 14, 7, 14, 2, 15, 
		7, 15, 2, 16, 7, 16, 2, 17, 7, 17, 1, 0, 1, 0, 1, 0, 3, 0, 40, 8, 0, 1, 
		1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 3, 1, 50, 8, 1, 1, 2, 1, 
		2, 5, 2, 54, 8, 2, 10, 2, 12, 2, 57, 9, 2, 1, 2, 1, 2, 1, 3, 1, 3, 1, 
		3, 3, 3, 64, 8, 3, 1, 4, 1, 4, 1, 4, 3, 4, 69, 8, 4, 1, 5, 1, 5, 1, 5, 
		1, 5, 4, 5, 75, 8, 5, 11, 5, 12, 5, 76, 1, 6, 1, 6, 1, 6, 5, 6, 82, 8, 
		6, 10, 6, 12, 6, 85, 9, 6, 1, 6, 1, 6, 3, 6, 89, 8, 6, 1, 6, 1, 6, 3, 
		6, 93, 8, 6, 1, 7, 1, 7, 1, 7, 1, 7, 4, 7, 99, 8, 7, 11, 7, 12, 7, 100, 
		1, 8, 1, 8, 1, 8, 5, 8, 106, 8, 8, 10, 8, 12, 8, 109, 9, 8, 1, 8, 1, 8, 
		3, 8, 113, 8, 8, 1, 9, 1, 9, 1, 9, 1, 9, 3, 9, 119, 8, 9, 1, 9, 1, 9, 
		1, 9, 1, 9, 1, 9, 1, 9, 3, 9, 127, 8, 9, 1, 9, 5, 9, 130, 8, 9, 10, 9, 
		12, 9, 133, 9, 9, 1, 9, 1, 9, 5, 9, 137, 8, 9, 10, 9, 12, 9, 140, 9, 9, 
		1, 9, 1, 9, 3, 9, 144, 8, 9, 1, 10, 1, 10, 1, 10, 5, 10, 149, 8, 10, 10, 
		10, 12, 10, 152, 9, 10, 1, 10, 3, 10, 155, 8, 10, 1, 11, 1, 11, 1, 11, 
		5, 11, 160, 8, 11, 10, 11, 12, 11, 163, 9, 11, 1, 11, 1, 11, 1, 11, 1, 
		12, 1, 12, 1, 12, 1, 12, 4, 12, 172, 8, 12, 11, 12, 12, 12, 173, 1, 12, 
		1, 12, 1, 12, 1, 12, 4, 12, 180, 8, 12, 11, 12, 12, 12, 181, 3, 12, 184, 
		8, 12, 1, 13, 1, 13, 1, 14, 1, 14, 1, 14, 1, 14, 1, 14, 1, 15, 1, 15, 
		1, 15, 5, 15, 196, 8, 15, 10, 15, 12, 15, 199, 9, 15, 1, 15, 1, 15, 1, 
		15, 1, 15, 5, 15, 205, 8, 15, 10, 15, 12, 15, 208, 9, 15, 1, 15, 3, 15, 
		211, 8, 15, 1, 16, 1, 16, 1, 16, 1, 16, 1, 17, 1, 17, 1, 17, 1, 17, 1, 
		17, 1, 17, 5, 17, 223, 8, 17, 10, 17, 12, 17, 226, 9, 17, 3, 17, 228, 
		8, 17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 17, 5, 17, 235, 8, 17, 10, 17, 12, 
		17, 238, 9, 17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 17, 
		1, 17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 17, 3, 17, 255, 8, 17, 1, 
		17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 
		17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 17, 1, 
		17, 1, 17, 1, 17, 1, 17, 5, 17, 281, 8, 17, 10, 17, 12, 17, 284, 9, 17, 
		1, 17, 0, 1, 34, 18, 0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 
		28, 30, 32, 34, 0, 10, 1, 0, 9, 10, 2, 0, 17, 19, 52, 52, 2, 0, 7, 7, 
		20, 21, 2, 0, 51, 51, 53, 54, 2, 0, 18, 19, 23, 25, 1, 0, 27, 30, 1, 0, 
		31, 32, 3, 0, 7, 7, 20, 20, 33, 38, 1, 0, 39, 40, 1, 0, 41, 43, 313, 0, 
		39, 1, 0, 0, 0, 2, 49, 1, 0, 0, 0, 4, 55, 1, 0, 0, 0, 6, 60, 1, 0, 0, 
		0, 8, 68, 1, 0, 0, 0, 10, 70, 1, 0, 0, 0, 12, 78, 1, 0, 0, 0, 14, 94, 
		1, 0, 0, 0, 16, 102, 1, 0, 0, 0, 18, 114, 1, 0, 0, 0, 20, 145, 1, 0, 0, 
		0, 22, 156, 1, 0, 0, 0, 24, 183, 1, 0, 0, 0, 26, 185, 1, 0, 0, 0, 28, 
		187, 1, 0, 0, 0, 30, 210, 1, 0, 0, 0, 32, 212, 1, 0, 0, 0, 34, 254, 1, 
		0, 0, 0, 36, 40, 3, 28, 14, 0, 37, 40, 3, 32, 16, 0, 38, 40, 3, 2, 1, 
		0, 39, 36, 1, 0, 0, 0, 39, 37, 1, 0, 0, 0, 39, 38, 1, 0, 0, 0, 40, 1, 
		1, 0, 0, 0, 41, 42, 5, 1, 0, 0, 42, 43, 3, 34, 17, 0, 43, 44, 5, 2, 0, 
		0, 44, 50, 1, 0, 0, 0, 45, 46, 5, 49, 0, 0, 46, 47, 3, 34, 17, 0, 47, 
		48, 5, 2, 0, 0, 48, 50, 1, 0, 0, 0, 49, 41, 1, 0, 0, 0, 49, 45, 1, 0, 
		0, 0, 50, 3, 1, 0, 0, 0, 51, 54, 3, 6, 3, 0, 52, 54, 3, 8, 4, 0, 53, 51, 
		1, 0, 0, 0, 53, 52, 1, 0, 0, 0, 54, 57, 1, 0, 0, 0, 55, 53, 1, 0, 0, 0, 
		55, 56, 1, 0, 0, 0, 56, 58, 1, 0, 0, 0, 57, 55, 1, 0, 0, 0, 58, 59, 5, 
		0, 0, 1, 59, 5, 1, 0, 0, 0, 60, 61, 5, 3, 0, 0, 61, 63, 5, 55, 0, 0, 62, 
		64, 5, 2, 0, 0, 63, 62, 1, 0, 0, 0, 63, 64, 1, 0, 0, 0, 64, 7, 1, 0, 0, 
		0, 65, 69, 3, 10, 5, 0, 66, 69, 3, 14, 7, 0, 67, 69, 3, 18, 9, 0, 68, 
		65, 1, 0, 0, 0, 68, 66, 1, 0, 0, 0, 68, 67, 1, 0, 0, 0, 69, 9, 1, 0, 0, 
		0, 70, 74, 5, 4, 0, 0, 71, 72, 3, 12, 6, 0, 72, 73, 5, 2, 0, 0, 73, 75, 
		1, 0, 0, 0, 74, 71, 1, 0, 0, 0, 75, 76, 1, 0, 0, 0, 76, 74, 1, 0, 0, 0, 
		76, 77, 1, 0, 0, 0, 77, 11, 1, 0, 0, 0, 78, 83, 5, 52, 0, 0, 79, 80, 5, 
		5, 0, 0, 80, 82, 5, 52, 0, 0, 81, 79, 1, 0, 0, 0, 82, 85, 1, 0, 0, 0, 
		83, 81, 1, 0, 0, 0, 83, 84, 1, 0, 0, 0, 84, 88, 1, 0, 0, 0, 85, 83, 1, 
		0, 0, 0, 86, 87, 5, 6, 0, 0, 87, 89, 3, 26, 13, 0, 88, 86, 1, 0, 0, 0, 
		88, 89, 1, 0, 0, 0, 89, 92, 1, 0, 0, 0, 90, 91, 5, 7, 0, 0, 91, 93, 3, 
		34, 17, 0, 92, 90, 1, 0, 0, 0, 92, 93, 1, 0, 0, 0, 93, 13, 1, 0, 0, 0, 
		94, 98, 5, 8, 0, 0, 95, 96, 3, 16, 8, 0, 96, 97, 5, 2, 0, 0, 97, 99, 1, 
		0, 0, 0, 98, 95, 1, 0, 0, 0, 99, 100, 1, 0, 0, 0, 100, 98, 1, 0, 0, 0, 
		100, 101, 1, 0, 0, 0, 101, 15, 1, 0, 0, 0, 102, 107, 5, 52, 0, 0, 103, 
		104, 5, 5, 0, 0, 104, 106, 5, 52, 0, 0, 105, 103, 1, 0, 0, 0, 106, 109, 
		1, 0, 0, 0, 107, 105, 1, 0, 0, 0, 107, 108, 1, 0, 0, 0, 108, 112, 1, 0, 
		0, 0, 109, 107, 1, 0, 0, 0, 110, 111, 5, 7, 0, 0, 111, 113, 3, 26, 13, 
		0, 112, 110, 1, 0, 0, 0, 112, 113, 1, 0, 0, 0, 113, 17, 1, 0, 0, 0, 114, 
		115, 7, 0, 0, 0, 115, 116, 5, 52, 0, 0, 116, 118, 5, 11, 0, 0, 117, 119, 
		3, 20, 10, 0, 118, 117, 1, 0, 0, 0, 118, 119, 1, 0, 0, 0, 119, 120, 1, 
		0, 0, 0, 120, 121, 5, 12, 0, 0, 121, 122, 5, 13, 0, 0, 122, 123, 5, 11, 
		0, 0, 123, 124, 3, 20, 10, 0, 124, 126, 5, 12, 0, 0, 125, 127, 5, 2, 0, 
		0, 126, 125, 1, 0, 0, 0, 126, 127, 1, 0, 0, 0, 127, 131, 1, 0, 0, 0, 128, 
		130, 3, 24, 12, 0, 129, 128, 1, 0, 0, 0, 130, 133, 1, 0, 0, 0, 131, 129, 
		1, 0, 0, 0, 131, 132, 1, 0, 0, 0, 132, 134, 1, 0, 0, 0, 133, 131, 1, 0, 
		0, 0, 134, 138, 5, 14, 0, 0, 135, 137, 3, 0, 0, 0, 136, 135, 1, 0, 0, 
		0, 137, 140, 1, 0, 0, 0, 138, 136, 1, 0, 0, 0, 138, 139, 1, 0, 0, 0, 139, 
		141, 1, 0, 0, 0, 140, 138, 1, 0, 0, 0, 141, 143, 5, 15, 0, 0, 142, 144, 
		5, 2, 0, 0, 143, 142, 1, 0, 0, 0, 143, 144, 1, 0, 0, 0, 144, 19, 1, 0, 
		0, 0, 145, 150, 3, 22, 11, 0, 146, 147, 5, 2, 0, 0, 147, 149, 3, 22, 11, 
		0, 148, 146, 1, 0, 0, 0, 149, 152, 1, 0, 0, 0, 150, 148, 1, 0, 0, 0, 150, 
		151, 1, 0, 0, 0, 151, 154, 1, 0, 0, 0, 152, 150, 1, 0, 0, 0, 153, 155, 
		5, 2, 0, 0, 154, 153, 1, 0, 0, 0, 154, 155, 1, 0, 0, 0, 155, 21, 1, 0, 
		0, 0, 156, 161, 5, 52, 0, 0, 157, 158, 5, 5, 0, 0, 158, 160, 5, 52, 0, 
		0, 159, 157, 1, 0, 0, 0, 160, 163, 1, 0, 0, 0, 161, 159, 1, 0, 0, 0, 161, 
		162, 1, 0, 0, 0, 162, 164, 1, 0, 0, 0, 163, 161, 1, 0, 0, 0, 164, 165, 
		5, 6, 0, 0, 165, 166, 3, 26, 13, 0, 166, 23, 1, 0, 0, 0, 167, 171, 5, 
		16, 0, 0, 168, 169, 3, 22, 11, 0, 169, 170, 5, 2, 0, 0, 170, 172, 1, 0, 
		0, 0, 171, 168, 1, 0, 0, 0, 172, 173, 1, 0, 0, 0, 173, 171, 1, 0, 0, 0, 
		173, 174, 1, 0, 0, 0, 174, 184, 1, 0, 0, 0, 175, 179, 5, 4, 0, 0, 176, 
		177, 3, 12, 6, 0, 177, 178, 5, 2, 0, 0, 178, 180, 1, 0, 0, 0, 179, 176, 
		1, 0, 0, 0, 180, 181, 1, 0, 0, 0, 181, 179, 1, 0, 0, 0, 181, 182, 1, 0, 
		0, 0, 182, 184, 1, 0, 0, 0, 183, 167, 1, 0, 0, 0, 183, 175, 1, 0, 0, 0, 
		184, 25, 1, 0, 0, 0, 185, 186, 7, 1, 0, 0, 186, 27, 1, 0, 0, 0, 187, 188, 
		3, 30, 15, 0, 188, 189, 7, 2, 0, 0, 189, 190, 3, 34, 17, 0, 190, 191, 
		5, 2, 0, 0, 191, 29, 1, 0, 0, 0, 192, 197, 5, 52, 0, 0, 193, 194, 5, 5, 
		0, 0, 194, 196, 5, 52, 0, 0, 195, 193, 1, 0, 0, 0, 196, 199, 1, 0, 0, 
		0, 197, 195, 1, 0, 0, 0, 197, 198, 1, 0, 0, 0, 198, 211, 1, 0, 0, 0, 199, 
		197, 1, 0, 0, 0, 200, 201, 5, 11, 0, 0, 201, 206, 5, 52, 0, 0, 202, 203, 
		5, 5, 0, 0, 203, 205, 5, 52, 0, 0, 204, 202, 1, 0, 0, 0, 205, 208, 1, 
		0, 0, 0, 206, 204, 1, 0, 0, 0, 206, 207, 1, 0, 0, 0, 207, 209, 1, 0, 0, 
		0, 208, 206, 1, 0, 0, 0, 209, 211, 5, 12, 0, 0, 210, 192, 1, 0, 0, 0, 
		210, 200, 1, 0, 0, 0, 211, 31, 1, 0, 0, 0, 212, 213, 5, 22, 0, 0, 213, 
		214, 3, 34, 17, 0, 214, 215, 5, 2, 0, 0, 215, 33, 1, 0, 0, 0, 216, 217, 
		6, 17, -1, 0, 217, 218, 5, 52, 0, 0, 218, 227, 5, 11, 0, 0, 219, 224, 
		3, 34, 17, 0, 220, 221, 5, 5, 0, 0, 221, 223, 3, 34, 17, 0, 222, 220, 
		1, 0, 0, 0, 223, 226, 1, 0, 0, 0, 224, 222, 1, 0, 0, 0, 224, 225, 1, 0, 
		0, 0, 225, 228, 1, 0, 0, 0, 226, 224, 1, 0, 0, 0, 227, 219, 1, 0, 0, 0, 
		227, 228, 1, 0, 0, 0, 228, 229, 1, 0, 0, 0, 229, 255, 5, 12, 0, 0, 230, 
		231, 5, 11, 0, 0, 231, 236, 3, 34, 17, 0, 232, 233, 5, 5, 0, 0, 233, 235, 
		3, 34, 17, 0, 234, 232, 1, 0, 0, 0, 235, 238, 1, 0, 0, 0, 236, 234, 1, 
		0, 0, 0, 236, 237, 1, 0, 0, 0, 237, 239, 1, 0, 0, 0, 238, 236, 1, 0, 0, 
		0, 239, 240, 5, 12, 0, 0, 240, 255, 1, 0, 0, 0, 241, 255, 7, 3, 0, 0, 
		242, 255, 5, 52, 0, 0, 243, 244, 7, 4, 0, 0, 244, 255, 3, 34, 17, 11, 
		245, 246, 5, 31, 0, 0, 246, 255, 3, 34, 17, 8, 247, 248, 5, 46, 0, 0, 
		248, 249, 3, 34, 17, 0, 249, 250, 5, 47, 0, 0, 250, 251, 3, 34, 17, 0, 
		251, 252, 5, 48, 0, 0, 252, 253, 3, 34, 17, 1, 253, 255, 1, 0, 0, 0, 254, 
		216, 1, 0, 0, 0, 254, 230, 1, 0, 0, 0, 254, 241, 1, 0, 0, 0, 254, 242, 
		1, 0, 0, 0, 254, 243, 1, 0, 0, 0, 254, 245, 1, 0, 0, 0, 254, 247, 1, 0, 
		0, 0, 255, 282, 1, 0, 0, 0, 256, 257, 10, 10, 0, 0, 257, 258, 5, 26, 0, 
		0, 258, 281, 3, 34, 17, 10, 259, 260, 10, 9, 0, 0, 260, 261, 7, 5, 0, 
		0, 261, 281, 3, 34, 17, 10, 262, 263, 10, 7, 0, 0, 263, 264, 7, 6, 0, 
		0, 264, 281, 3, 34, 17, 8, 265, 266, 10, 6, 0, 0, 266, 267, 7, 7, 0, 0, 
		267, 281, 3, 34, 17, 7, 268, 269, 10, 5, 0, 0, 269, 270, 7, 8, 0, 0, 270, 
		281, 3, 34, 17, 6, 271, 272, 10, 4, 0, 0, 272, 273, 7, 9, 0, 0, 273, 281, 
		3, 34, 17, 5, 274, 275, 10, 3, 0, 0, 275, 276, 5, 44, 0, 0, 276, 281, 
		3, 34, 17, 3, 277, 278, 10, 2, 0, 0, 278, 279, 5, 45, 0, 0, 279, 281, 
		3, 34, 17, 2, 280, 256, 1, 0, 0, 0, 280, 259, 1, 0, 0, 0, 280, 262, 1, 
		0, 0, 0, 280, 265, 1, 0, 0, 0, 280, 268, 1, 0, 0, 0, 280, 271, 1, 0, 0, 
		0, 280, 274, 1, 0, 0, 0, 280, 277, 1, 0, 0, 0, 281, 284, 1, 0, 0, 0, 282, 
		280, 1, 0, 0, 0, 282, 283, 1, 0, 0, 0, 283, 35, 1, 0, 0, 0, 284, 282, 
		1, 0, 0, 0, 33, 39, 49, 53, 55, 63, 68, 76, 83, 88, 92, 100, 107, 112, 
		118, 126, 131, 138, 143, 150, 154, 161, 173, 181, 183, 197, 206, 210, 
		224, 227, 236, 254, 280, 282
	];
}
