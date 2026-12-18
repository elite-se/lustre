// The V4 core shared by every dialect (PLAN.md section 4.2). Dialect grammars
// import this file and override the rules marked "extension point".
grammar LustreCore;

program
    : (include | declaration)* EOF
    ;

include
    : 'include' path=STRING ';'?
    ;

// Extension point.
declaration
    : constDecl
    | typeDecl
    | nodeDecl
    ;

constDecl
    : 'const' (constDef ';')+
    ;

// One rule for every form, so that the parser never has to look ahead past the
// type to tell them apart; the lowering code rejects the combinations that
// make no sense. Without a value, the constant's value comes from outside the
// program.
constDef
    : IDENT (',' IDENT)* (':' typeName)? ('=' expr)?
    ;

typeDecl
    : 'type' (typeDef ';')+
    ;

// Without a right-hand side the type is abstract.
typeDef
    : IDENT (',' IDENT)* ('=' typeName)?
    ;

// Kind 2 accepts a node without outputs, `returns ()`, whose only purpose is
// its properties.
nodeDecl
    : kind=('node' | 'function') name=IDENT
      '(' inputs=paramList? ')' 'returns' '(' outputs=paramList? ')' ';'?
      localDecl*
      'let' bodyItem* 'tel' ';'?
    ;

paramList
    : paramGroup (';' paramGroup)* ';'?
    ;

paramGroup
    : IDENT (',' IDENT)* ':' typeName
    ;

localDecl
    : 'var' (paramGroup ';')+                # localVars
    | 'const' (constDef ';')+                # localConsts
    ;

// `int^3` is an array of three `int`; `int^2^3` an array of three `int^2`.
// As in Kind 2, a subrange is of `int` only, and `subrange [0, 3] of int ^ 2`
// is an array of two subranges. `*` leaves a side open. A refinement type,
// `subtype { v: int | v > 0 }`, is the values of a type that make the
// predicate true.
typeName
    : 'bool'
    | 'int'
    | 'real'
    | MACHINE_TYPE
    | IDENT
    | 'subrange' '[' low=rangeBound ',' high=rangeBound ']' 'of' 'int'
    | 'subtype' '{' variable=IDENT ':' typeName '|' predicate=expr '}'
    | typeName '^' arraySize
    // `[int, bool]`: a tuple, whose elements `t[0]`, `t[1]` have these types.
    | '[' typeName (',' typeName)* ']'
    ;

rangeBound
    : '*'
    | expr
    ;

// Not a whole expression, so that `int^2^3` is not `int^(2^3)`.
arraySize
    : INT
    | IDENT
    | '(' expr ')'
    ;

// Extension point.
bodyItem
    : equation
    | assertion
    ;

// `==` and `:=` are accepted for the same reason as the foreign operators in
// `expr` below.
equation
    : lhs op=('=' | '==' | ':=') expr ';'
    ;

// `x = e` inside a record value: `point { x = 1; y = 2 }`.
fieldValue
    : IDENT '=' expr
    ;

lhs
    : target (',' target)*
    | '(' target (',' target)* ')'
    ;

// `A[i] = e` defines every element of `A`, with `i` its index in `e`.
target
    : IDENT ('[' IDENT ']')*
    ;

assertion
    : 'assert' expr ';'
    ;

// Alternatives are listed from highest to lowest precedence. The order is the
// one of Kind 2, which differs from Lustre V4 in two places: `fby` binds
// tighter than the arithmetic operators, and unary minus binds looser than
// `*`, so that `- a mod b` means `-(a mod b)`.
//
// Indexing binds tightest, and `x^n` (`n` copies of `x`) tighter than `*`,
// as in Kind 2.
//
// The machine integers come from Kind 2 too. Its shifts bind tighter than
// `*`, then its bitwise `&&` and `||`, in that order, and a conversion such as
// `int8 e` reaches as far right as it can, like `if`: `int8 1 + x` is
// `int8 (1 + x)`. Kind 2 rejects `a lsh b lsh c`; the lowering code reports it.
//
// No two alternatives start with the same tokens. The parser then sees an
// error at the token where it occurs, not at the end of a failed lookahead.
//
// `when` binds loosest, as in Kind 2, which allows it only as the whole of a
// case of `merge`; the typechecker reports it anywhere else.
//
// `==` and `!=` are not Lustre. The grammar accepts them so that the parser
// can name the Lustre operator and carry on; the lowering code reports them as
// errors. `!`, `&&` and `||` are Kind 2's bitwise operators on machine
// integers; on `bool`, the typechecker names `not`, `and` and `or`.
//
// `when c then a else b` and `a ==> b` are Kind 2's lazy `if` and `=>`: their
// branches, and operands, have no state. So is the update `a with .x = e`, which Kind 2
// reserves but does not support, and a record value without the name of its
// type, `{ x = 1 }`. A mode reference, `::m`, is only for contracts; the
// lowering code reports one anywhere else.
expr
    // `a[i]`, or `a[i := x; j := y]`, `r[f := x]`, `t[0 := x]`: a copy of
    // an array, a record or a tuple with these elements or fields changed.
    // One alternative, so that a mistake inside reads as one error.
    : expr '[' index=expr (':=' value=expr (';' assignment)*)? ']'     # index
    | expr '.' field=IDENT                                             # field
    | callee=IDENT '(' (expr (',' expr)*)? ')'                         # call
    | '(' clockedCall ')' callArgs                                     # clocked
    | 'condact' '(' expr ',' activated callArgs (',' expr)* ')'        # condact
    | 'merge' ( '(' on=IDENT ';' expr ';' expr ')'
              | on=IDENT mergeCase+ )                                  # merge
    | kind=IDENT? '{' (fieldValue (';' fieldValue)* ';'?)? '}'         # record
    // `(e : T)`, a type ascription, shares the `(` of the others: as one
    // alternative, a mistake inside reads as one.
    | '(' expr ((',' expr)* | ':' typeName) ')'                        # paren
    | '[' expr (',' expr)* ']'                                         # array
    // `'(a, b)`: a value of the tuple type `[int, bool]`.
    | '\'' '(' expr (',' expr)* ')'                                   # tuple
    | '::' IDENT ('::' IDENT)*                                         # modeRef
    | kind=('any' | 'choose')
      ( '{' variable=IDENT ':' typeName '|' predicate=expr '}'
      | '@' '<' typeName '>' )                                         # any
    | value=(BOOL | INT | REAL)                                        # literal
    | IDENT                                                            # name
    | op=('not' | '!' | 'pre' | 'current' | 'int' | 'real') expr       # unary
    | expr '^' count=expr                                              # repeat
    | <assoc=right> expr op='fby' expr                                 # binary
    | expr op=('lsh' | 'rsh') expr                                     # binary
    | expr op='&&' expr                                                # binary
    | expr op='||' expr                                                # binary
    | expr op=('*' | '/' | 'div' | 'mod') expr                         # binary
    | op='-' expr                                                      # unary
    | expr op=('+' | '-') expr                                         # binary
    | expr op=('=' | '<>' | '<' | '<=' | '>' | '>=' | '==' | '!=') expr  # binary
    | expr op=('and' | AND_THEN) expr                                  # binary
    | expr op=('or' | 'xor' | OR_ELSE) expr                            # binary
    | <assoc=right> expr op=('=>' | '==>') expr                        # binary
    | <assoc=right> expr op='->' expr                                  # binary
    | kind=('if' | 'when') expr 'then' expr 'else' expr                # ite
    | op=MACHINE_TYPE expr                                             # unary
    | expr keyword='with' ('.' IDENT | '[' expr ']')+ '=' expr         # update
    | expr 'when' clock                                                # when
    ;

// `j := y` in `a[i := x; j := y]`: an index or a field, and its new value.
assignment
    : at=expr ':=' value=expr
    ;

// `(true -> e)`, `(A -> e)`: a case of `merge c (...) (...)`. A case
// without its label is parsed too, so that the lowering code can say what is
// missing.
mergeCase
    : '(' label=(BOOL | IDENT) '->' expr ')'
    | '(' unlabelled=expr ')'
    ;

// `activate N every c`, with what the outputs are before the first tick, or
// `restart N every r`. An activated node may be restarted too, written either
// way: `activate (restart N every r) every c` or `activate N every c restart
// every r`. The defaults are a list, `initial default 0, 1`, or a tuple.
clockedCall
    : 'activate' activated 'every' every=expr
      (initial='initial' 'default' expr (',' expr)*)? ('restart' 'every' restart=expr)?
    | 'restart' callee=IDENT 'every' every=expr
    ;

activated
    : callee=IDENT
    | '(' 'restart' callee=IDENT 'every' expr ')'
    ;

callArgs
    : '(' (expr (',' expr)*)? ')'
    ;

// The clock of `e when c`: `c`, `not c`, or `A(c)` for a value of an
// enumeration.
clock
    : negated='not'? (name=IDENT | '(' name=IDENT ')')
    | variant=IDENT '(' name=IDENT ')'
    ;

BOOL       : 'true' | 'false' ;
// `a and then b` and `a or else b`, as in Kind 2: `and` and `or` whose
// operands have no state.
AND_THEN   : 'and' [ \t\r\n]+ 'then' ;
OR_ELSE    : 'or' [ \t\r\n]+ 'else' ;
MACHINE_TYPE
           : 'int8' | 'int16' | 'int32' | 'int64'
           | 'uint8' | 'uint16' | 'uint32' | 'uint64'
           ;
IDENT      : [a-zA-Z_] [a-zA-Z_0-9]* ;
// As in Kind 2: `.5` and `1.e3` are reals, `1.` is not.
REAL       : [0-9]* '.' [0-9]+ EXPONENT? | [0-9]+ '.'? EXPONENT ;
INT        : [0-9]+ ;
STRING     : '"' ~["\r\n]* '"' ;
SL_COMMENT : '--' ~[\r\n]* -> channel(HIDDEN) ;
ML_COMMENT : ('(*' .*? '*)' | '/*' .*? '*/') -> channel(HIDDEN) ;
WS         : [ \t\r\n]+ -> skip ;

fragment EXPONENT : [eE] [+-]? [0-9]+ ;
