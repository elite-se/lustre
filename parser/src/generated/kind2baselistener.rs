// Generated from Kind2.g4 by ANTLR 4.13.2

use super::kind2parser::*;
use antlr4rust::tree::ParseTreeListener;

// A complete Visitor for a parse tree produced by Kind2Parser.

pub trait Kind2BaseListener<'input>:
    ParseTreeListener<'input, Kind2ParserContextType> {

    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_paramgroup(&mut self, _ctx: &ParamGroupContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_paramgroup(&mut self, _ctx: &ParamGroupContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_bodyitem(&mut self, _ctx: &BodyItemContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_bodyitem(&mut self, _ctx: &BodyItemContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_property(&mut self, _ctx: &PropertyContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_property(&mut self, _ctx: &PropertyContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_mainannotation(&mut self, _ctx: &MainAnnotationContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_mainannotation(&mut self, _ctx: &MainAnnotationContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_program(&mut self, _ctx: &ProgramContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_program(&mut self, _ctx: &ProgramContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_include(&mut self, _ctx: &IncludeContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_include(&mut self, _ctx: &IncludeContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_declaration(&mut self, _ctx: &DeclarationContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_declaration(&mut self, _ctx: &DeclarationContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_constdecl(&mut self, _ctx: &ConstDeclContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_constdecl(&mut self, _ctx: &ConstDeclContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_constdef(&mut self, _ctx: &ConstDefContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_constdef(&mut self, _ctx: &ConstDefContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_typedecl(&mut self, _ctx: &TypeDeclContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_typedecl(&mut self, _ctx: &TypeDeclContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_typedef(&mut self, _ctx: &TypeDefContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_typedef(&mut self, _ctx: &TypeDefContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_nodedecl(&mut self, _ctx: &NodeDeclContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_nodedecl(&mut self, _ctx: &NodeDeclContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_paramlist(&mut self, _ctx: &ParamListContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_paramlist(&mut self, _ctx: &ParamListContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_localvars(&mut self, _ctx: &LocalVarsContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_localvars(&mut self, _ctx: &LocalVarsContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_localconsts(&mut self, _ctx: &LocalConstsContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_localconsts(&mut self, _ctx: &LocalConstsContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_typename(&mut self, _ctx: &TypeNameContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_typename(&mut self, _ctx: &TypeNameContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_equation(&mut self, _ctx: &EquationContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_equation(&mut self, _ctx: &EquationContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_lhs(&mut self, _ctx: &LhsContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_lhs(&mut self, _ctx: &LhsContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_assertion(&mut self, _ctx: &AssertionContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_assertion(&mut self, _ctx: &AssertionContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_call(&mut self, _ctx: &CallContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_call(&mut self, _ctx: &CallContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_paren(&mut self, _ctx: &ParenContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_paren(&mut self, _ctx: &ParenContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_binary(&mut self, _ctx: &BinaryContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_binary(&mut self, _ctx: &BinaryContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_name(&mut self, _ctx: &NameContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_name(&mut self, _ctx: &NameContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_unary(&mut self, _ctx: &UnaryContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_unary(&mut self, _ctx: &UnaryContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_ite(&mut self, _ctx: &IteContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_ite(&mut self, _ctx: &IteContext<'input>) {}


    /**
     * Enter a parse tree produced by \{@link Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn enter_literal(&mut self, _ctx: &LiteralContext<'input>) {}
    /**
     * Exit a parse tree produced by \{@link  Kind2BaseParser#s}.
     * @param ctx the parse tree
     */
    fn exit_literal(&mut self, _ctx: &LiteralContext<'input>) {}


}