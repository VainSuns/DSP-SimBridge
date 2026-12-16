# DSP-SimBridge tests

Run all currently implemented MATLAB tests from any working directory:

```matlab
repo = '<repo>';
addpath(fullfile(repo, 'tests'));
result = run_all_tests();
```

Run one category:

```matlab
result = run_all_tests('protocol');
```

Categories:

- `protocol`: V1 protocol baseline and golden frames.
- `pc`: PC mock repeatability checks. See [PC tests](pc/README.md) for standalone checks.

An empty category is reported as `NOT_IMPLEMENTED`; it is not treated as passing.
Record gate evidence using `test_result_schema.json` and actual command/environment data.

PC 测试仅覆盖工程、生成器、协议及 Host 自身功能。DSP 代码使用 TI 目标工具链检查，运行正确性由用户实机验证。
