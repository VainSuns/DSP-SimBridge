# PC tests

Run the deterministic standard-library mock matrix with:

```text
python tests/pc/run_sfun_pc_matrix.py
```

`sfun_mock_endpoint.py --help` documents the standalone endpoint CLI.

The SCI-S4-01 raw serial core test uses the production source with its
compile-time syscall/clock seam:

```text
gcc -std=c11 -Wall -Wextra -Werror -DPIL_PC_SERIAL_TEST_SEAM -Isimulink tests/pc/pc_serial_host_test.c simulink/pil_pc_serial.c -o "$env:TEMP\pc_serial_host_test.exe"
& "$env:TEMP\pc_serial_host_test.exe"
```

The SCI-S4-02 shared diagnostics adapter test uses the same production serial
source and validates SERIAL, partial TIMEOUT, stable serial stages, and an
existing protocol length diagnostic:

```text
gcc -std=c11 -Wall -Wextra -Werror -pedantic-errors -DPIL_PC_SERIAL_TEST_SEAM -Isimulink tests/pc/pc_error_host_test.c simulink/pil_pc_serial.c -o "$env:TEMP\pc_error_host_test.exe"
& "$env:TEMP\pc_error_host_test.exe"
```
