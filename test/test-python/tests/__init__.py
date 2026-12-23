"""The tests of the generated Python code and its runtime."""

import sys

# The generated packages are target folders of the compiler, which must hold only generated files,
# so importing them writes no `__pycache__` folder.
sys.dont_write_bytecode = True
