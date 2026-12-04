The program contains an `include`.

```lustre
include "library.lus"
```

The parser accepts `include`, but the toolchain does not read the named file
yet. Until it does, copy the declarations that the program needs into the same
file.
