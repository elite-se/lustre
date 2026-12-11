An `include` names a file that cannot be read.

```lustre
include "library.lus"
```

The path is read from the directory of the file that contains the `include`,
not from the directory the tool runs in. With `lustre --include-dir DIR`, the
directories given are searched next, in order. In the web app, the path names
another program open in the app.

A file is read once, however often it is included: a second `include` of it
adds nothing. The file given on the command line is not counted, so a file
that includes itself declares everything twice.

To fix the error, correct the path, or move the file next to the one that
includes it.
