// The `kind2` dialect: the V4 core plus the Kind 2 extensions we support.
grammar Kind2;

import LustreCore;

// `include "file.lus"`, as one token: without the file, `include` is a name,
// as in Kind 2.
include
    : directive=INCLUDE ';'?
    ;

declaration
    : constDecl
    | paramDecl
    | typeDecl
    | nodeDecl
    | contractDecl
    ;

// `param k: int;`: a constant whose value comes from outside the program, as
// `const k: int;`. The lowering code reports a value.
paramDecl
    : 'param' (constDef ';')+
    ;

// As in Kind 2: a contract comes after the signature and before the local
// variables; an `imported` node has no body, only a signature and perhaps a
// contract. The lowering code reports a body that is missing or too much.
// `opaque`: a call is known by the node's contract alone; `transparent`: by
// its body, as without either. The lowering code checks the combinations.
nodeDecl
    : opacity=('opaque' | 'transparent')? kind=('node' | 'function') imported='imported'? name=IDENT
      '(' inputs=paramList? ')' 'returns' '(' outputs=paramList? ')' ';'?
      contract?
      (localDecl* body='let' bodyItem* 'tel' ';'?)?
    ;

// `(*@contract ... *)` and `/*@contract ... */`, or `con ... noc`.
contract
    : CONTRACT_OPEN contractItem+ BLOCK_CLOSE
    | 'con' contractItem+ 'noc'
    ;

// A contract of its own, for nodes to import.
contractDecl
    : 'contract' name=IDENT
      '(' inputs=paramList? ')' 'returns' '(' outputs=paramList? ')' ';'
      'let' contractItem+ 'tel' ';'?
    ;

// `assume`, `guarantee`, `weakly`, `mode`, `require` and `ensure` are no
// keywords in Kind 2: a variable may have such a name. So the items that
// start with them are told apart by their shape, and the lowering code checks
// the words.
contractItem
    : 'var' name=IDENT ':' typeName '=' expr ';'                          # ghostVar
    | 'const' name=IDENT (':' typeName)? '=' expr ';'                     # ghostConst
    | 'import' name=IDENT '(' (expr (',' expr)*)? ')'
      'returns' '(' (IDENT (',' IDENT)*)? ')' ';'                         # importContract
    | word=IDENT label=STRING? expr ';'                                   # condition
    | weak=IDENT word=IDENT label=STRING? expr ';'                        # weakCondition
    | word=IDENT name=IDENT '(' modeItem* ')' ';'                         # modeDecl
    | 'assumption_vars' (IDENT (',' IDENT)*)? ';'                         # assumptionVars
    ;

// `require` or `ensure`.
modeItem
    : word=IDENT label=STRING? expr ';'
    ;

// An input can be marked `const`: its value is fixed for the whole run. A
// clock, `int when c`, is parsed so that the lowering code can say that Kind 2
// does not support it.
paramGroup
    : constant='const'? IDENT (',' IDENT)* ':' typeName ('|' refinement=expr)? ('when' clock)?
    ;

// As in Kind 2, an enumeration or a record can only be the whole definition
// of a named type: `type color = enum { red, green };`,
// `type point = struct { x, y: int };`. `struct` may be left out.
typeDef
    : IDENT (',' IDENT)* ('=' (typeName | enumType | recordType))?
    ;

recordType
    : 'struct'? '{' (fieldGroup (';' fieldGroup)* ';'?)? '}'
    ;

fieldGroup
    : IDENT (',' IDENT)* ':' typeName
    ;

enumType
    : 'enum' '{' IDENT (',' IDENT)* '}'
    ;

bodyItem
    : equation
    | assertion
    | property
    | mainAnnotation
    | ifBlock
    | whenBlock
    | condBlock
    | frameBlock
    ;

// Kind 2's blocks of equations. The lowering code turns each into one
// equation per variable it defines, and reports the items that Kind 2 does
// not allow inside: assertions, properties, `--%MAIN`, and some blocks in
// others.
//
// `if c then ... elsif d then ... else ... fi`
ifBlock
    : 'if' expr 'then' branch elsifBranch* ('else' otherwise=branch)? 'fi'
    ;

elsifBranch
    : 'elsif' expr 'then' branch
    ;

branch
    : bodyItem+
    ;

// `when c then ... else ... end`: a lazy `if`, whose branches have no state.
whenBlock
    : 'when' expr 'then' branch 'else' otherwise=branch 'end'
    ;

// `cond | c: ... | d: ... otherwise: ... end`: `when` blocks, one in another.
condBlock
    : 'cond' condCase+ 'otherwise' ':' otherwise=branch 'end'
    ;

condCase
    : '|' expr ':' branch
    ;

// `frame (y, z) y = 0; let ... tel`: in the body, a variable of the header
// that a branch leaves undefined keeps its value; before the first step, the
// initialization gives it one.
frameBlock
    : keyword='frame' '(' IDENT (',' IDENT)* ')' equation* 'let' bodyItem* 'tel'
    ;

// Also in a block comment, one property each: `(*%PROPERTY e; *)`. Kind 2
// allows `invariant` before the name, which changes nothing; a bound only
// after `reachable`, and `provided` only after neither and outside a block
// comment. One alternative for all, so that a mistake after `check` reads as
// one error; the lowering code reports a bound or `provided` out of place.
property
    : ('check' | PROPERTY) (reachable='reachable' | invariant='invariant')? name=STRING? expr
      (provided='provided' guard=expr | bound)? ';'
    | PROPERTY_BLOCK (reachable='reachable' | 'invariant')? name=STRING? expr bound? ';' BLOCK_CLOSE
    ;

// The steps of a run, counted from 0, in which `check reachable` looks.
bound
    : 'from' first=INT ('within' last=INT)?
    | 'within' last=INT
    | at='at' first=INT
    ;

// Marks the node as the one to analyse.
mainAnnotation
    : MAIN (':' value=BOOL)? ';'
    | MAIN_BLOCK (':' value=BOOL)? ';'? BLOCK_CLOSE
    ;

// Kind 2 writes some annotations inside line comments. A line that starts with
// `--%` or `--!` is an annotation if one of the keywords below follows, and an
// ordinary comment otherwise.
PROPERTY   : '--' [%!] 'PROPERTY' ;
MAIN       : '--' [%!] 'MAIN' ;
PROPERTY_BLOCK : ('(*' | '/*') [%!] 'PROPERTY' ;
MAIN_BLOCK     : ('(*' | '/*') [%!] 'MAIN' ;

CONTRACT_OPEN : '(*@contract' | '/*@contract' ;
BLOCK_CLOSE   : '*)' | '*/' ;

// Numbers as in the core, and as in Kind 2 also hexadecimal, with a lowercase
// `x` and `p`: integers `0x1F`, reals `0x1.8`, `0x.8`, `0x1.` and `0x1p4`,
// whose exponent after `p` is a power of 2. Lowering turns them into decimal
// digits.
REAL
    : [0-9]* '.' [0-9]+ EXPONENT? | [0-9]+ '.'? EXPONENT
    | '0x' (HEX+ '.' HEX* | '.' HEX+) HEX_EXPONENT? | '0x' HEX+ HEX_EXPONENT
    ;
INT : [0-9]+ | '0x' HEX+ ;

fragment HEX          : [0-9a-fA-F] ;
fragment HEX_EXPONENT : 'p' [+-]? [0-9]+ ;

// Also with a string that the line ends in: the lowering code reports it.
INCLUDE : 'include' [ \t\r\n]* '"' ~["\r\n]* '"'? ;

// Words that Kind 2 reserves for features that the dialect does not have
// yet. No rule uses them, so they are never names.
RESERVED
    : 'in' | 'forall'
    | 'exists'
    | 'uint' | 'sint'
    | 'history' | 'map' | 'set'
    ;

// A block comment, unless a contract or an annotation starts it:
// `(*@contract`, `(*%PROPERTY`, `(*!MAIN`.
ML_COMMENT
    : ( '(*' NOT_BLOCK_START .*? '*)'
      | '/*' NOT_BLOCK_START .*? '*/'
      | '(**)'
      | '/**/'
      ) -> channel(HIDDEN)
    ;

fragment NOT_BLOCK_START
    : ~[@%!]
    | '@' ~'c' | '@c' ~'o' | '@co' ~'n' | '@con' ~'t' | '@cont' ~'r'
    | '@contr' ~'a' | '@contra' ~'c' | '@contrac' ~'t'
    | [%!] ~[PM]
    | [%!] ('P' ~'R' | 'PR' ~'O' | 'PRO' ~'P' | 'PROP' ~'E' | 'PROPE' ~'R'
           | 'PROPER' ~'T' | 'PROPERT' ~'Y')
    | [%!] ('M' ~'A' | 'MA' ~'I' | 'MAI' ~'N')
    ;

// ANTLR has no "anything but these words", so the comment rule spells it out:
// the text after `--%` either differs from every keyword at some character
// (NOT_ANNOTATION), or the line ends in the middle of a keyword
// (ANNOTATION_PREFIX). A complete keyword is longer than any of these
// matches, so the annotation tokens above win.
SL_COMMENT
    : ( '//' ~[\r\n]*
      | '--' (~[%!\r\n] ~[\r\n]*)?
      | '--' [%!] NOT_ANNOTATION ~[\r\n]*
      | '--' [%!] ANNOTATION_PREFIX?
      ) -> channel(HIDDEN)
    ;

fragment NOT_ANNOTATION
    : ~[PM\r\n]
    | 'P' ~[R\r\n] | 'PR' ~[O\r\n] | 'PRO' ~[P\r\n] | 'PROP' ~[E\r\n]
    | 'PROPE' ~[R\r\n] | 'PROPER' ~[T\r\n] | 'PROPERT' ~[Y\r\n]
    | 'M' ~[A\r\n] | 'MA' ~[I\r\n] | 'MAI' ~[N\r\n]
    ;

fragment ANNOTATION_PREFIX
    : 'P' | 'PR' | 'PRO' | 'PROP' | 'PROPE' | 'PROPER' | 'PROPERT'
    | 'M' | 'MA' | 'MAI'
    ;
