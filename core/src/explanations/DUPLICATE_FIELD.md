A record type declares a field twice.

```lustre
type reading = struct { value: int; value: bool };
```

Kind 2 accepts the type. `r.value` then reads the first declaration, an `int`,
and a record value must give `value` something that fits both declarations:
here nothing does, so no value of the type can be written. This toolchain does
the same, and warns.

With the feature `duplicate-fields` off, the second declaration is an error
instead.

Remove one of the declarations, or give it a name of its own:

```lustre
type reading = struct { value: int; valid: bool };
```
