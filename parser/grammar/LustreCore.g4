// The V4 core shared by every dialect. Dialect grammars import this file and
// override the rules marked "extension point".
//
// M0 covers the subset needed to parse a plain node. M1 completes the core.
grammar LustreCore;

program
    : declaration* EOF
    ;

// Extension point.
declaration
    : nodeDecl
    ;

nodeDecl
    : 'node' name=IDENT '(' inputs=paramList? ')' 'returns' '(' outputs=paramList ')' ';'?
      localDecls?
      'let' bodyItem* 'tel' ';'?
    ;

paramList
    : paramGroup (';' paramGroup)* ';'?
    ;

paramGroup
    : IDENT (',' IDENT)* ':' typeName
    ;

localDecls
    : 'var' (paramGroup ';')+
    ;

typeName
    : 'bool'
    | 'int'
    | 'real'
    ;

// Extension point.
bodyItem
    : equation
    ;

equation
    : lhs '=' expr ';'
    ;

lhs
    : IDENT (',' IDENT)*
    | '(' IDENT (',' IDENT)* ')'
    ;

// Alternatives are listed from highest to lowest precedence.
expr
    : callee=IDENT '(' (expr (',' expr)*)? ')'                 # call
    | '(' expr ')'                                             # paren
    | value=(BOOL | INT | REAL)                                # literal
    | IDENT                                                    # name
    | op=('-' | 'pre') expr                                    # unary
    | expr op=('*' | '/' | 'div' | 'mod') expr                 # binary
    | expr op=('+' | '-') expr                                 # binary
    | op='not' expr                                            # unary
    | expr op=('=' | '<>' | '<' | '<=' | '>' | '>=') expr      # binary
    | expr op='and' expr                                       # binary
    | expr op=('or' | 'xor') expr                              # binary
    | <assoc=right> expr op='=>' expr                          # binary
    | <assoc=right> expr op='->' expr                          # binary
    | 'if' expr 'then' expr 'else' expr                        # ite
    ;

BOOL       : 'true' | 'false' ;
IDENT      : [a-zA-Z_] [a-zA-Z_0-9]* ;
REAL       : [0-9]+ '.' [0-9]* EXPONENT? | [0-9]+ EXPONENT ;
INT        : [0-9]+ ;
SL_COMMENT : '--' ~[\r\n]* -> channel(HIDDEN) ;
ML_COMMENT : ('(*' .*? '*)' | '/*' .*? '*/') -> channel(HIDDEN) ;
WS         : [ \t\r\n]+ -> skip ;

fragment EXPONENT : [eE] [+-]? [0-9]+ ;
