// The `kind2` dialect: the V4 core plus the Kind 2 extensions we support.
grammar Kind2;

import LustreCore;

bodyItem
    : equation
    | assertion
    | property
    ;

property
    : 'check' expr ';'
    | PROPERTY expr ';'
    ;

// Kind 2 writes some annotations inside line comments, so `--%` must not start
// an ordinary comment in this dialect.
PROPERTY   : '--%PROPERTY' ;
SL_COMMENT : '--' (~[%\r\n] ~[\r\n]*)? -> channel(HIDDEN) ;
