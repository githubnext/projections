Reports what this checkout needs to run its projections: the Git checkout, its
definitions, each projection's extractor program and files, the programs a
built-in extractor runs (`terraform`, `helm`, the project's `node`) and how to
install each missing one, custom renderer bundles (and running development
servers), custom comparator files, the agent skill and a browser for images and
renderer checks; what `projections explore` says each adopted proposal still
needs (to install, build or configure); and, without declared prepare steps,
whether the package manager a commit's own Node install would run is on PATH.
Runs no repository code and changes nothing.
