// The `kind2` dialect: the V4 core plus the Kind 2 extensions we support.
grammar Kind2;

import LustreCore;

// An input can be marked `const`: its value is fixed for the whole run.
paramGroup
    : constant='const'? IDENT (',' IDENT)* ':' typeName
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
    ;

property
    : ('check' | PROPERTY) name=STRING? expr ';'
    ;

// Marks the node as the one to analyse.
mainAnnotation
    : MAIN (':' value=BOOL)? ';'
    ;

// Kind 2 writes some annotations inside line comments. A line that starts with
// `--%` or `--!` is an annotation if one of the keywords below follows, and an
// ordinary comment otherwise.
PROPERTY   : '--' [%!] 'PROPERTY' ;
MAIN       : '--' [%!] 'MAIN' ;

// ANTLR has no "anything but these words", so the comment rule spells it out:
// the text after `--%` either differs from every keyword at some character
// (NOT_ANNOTATION), or the line ends in the middle of a keyword
// (ANNOTATION_PREFIX). A complete keyword is longer than any of these
// matches, so the annotation tokens above win.
SL_COMMENT
    : ( '--' (~[%!\r\n] ~[\r\n]*)?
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
