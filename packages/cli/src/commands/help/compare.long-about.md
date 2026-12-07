Extracts two revisions with one projection definition, runs its comparator and
presents how one became the other: as accessible text, the saved comparison
document (--json), an image (--png) or a self-contained interactive page
(--html).\
\<BASE>..\<HEAD> compares two revisions; \<BASE>...\<HEAD> compares from their
merge base, as a pull request does; one revision compares with the working tree.
An empty side means HEAD.

The base revision's definition applies to both. When neither revision defines
the projection, as with one just adopted and not yet committed, the working
tree's applies instead, with a note saying so.
