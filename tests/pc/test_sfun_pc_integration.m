classdef test_sfun_pc_integration < matlab.unittest.TestCase
    properties
        RepositoryRoot
        Python
    end

    methods (TestClassSetup)
        function setup(testCase)
            testCase.RepositoryRoot = fileparts(fileparts(fileparts(mfilename('fullpath'))));
            testCase.applyFixture(matlab.unittest.fixtures.PathFixture( ...
                fullfile(testCase.RepositoryRoot, 'tests', 'pc')));
            configured = pyenv;
            testCase.Python = configured.Executable;
            testCase.assertTrue(isfile(testCase.Python), 'A real Python executable is required.');
        end
    end

    methods (Test)
        function testMockRepeatability(testCase)
            script = fullfile(testCase.RepositoryRoot, 'tests', 'pc', ...
                'run_sfun_pc_matrix.py');
            cacheFolder = fullfile(testCase.RepositoryRoot, 'tests', 'pc', ...
                '__pycache__');
            source = fileread(script);
            disablePosition = strfind(source, 'sys.dont_write_bytecode = True');
            importPosition = strfind(source, 'from sfun_mock_endpoint import');
            testCase.assertFalse(isfolder(cacheFolder), ...
                'The test must start without a repository Python cache.');
            testCase.verifyNotEmpty(disablePosition);
            testCase.verifyNotEmpty(importPosition);
            testCase.verifyLessThan(disablePosition(1), importPosition(1));

            verify_mock_run(testCase, script, cacheFolder);
            verify_mock_run(testCase, script, cacheFolder);
        end
    end
end

function verify_mock_run(testCase, script, cacheFolder)
[status, output] = system(sprintf('"%s" "%s" 2>&1', ...
    testCase.Python, script));
testCase.verifyEqual(status, 0, output);
testCase.verifySubstring(output, ...
    'MOCK_REPEATABILITY=PASS scenarios=13 repeats=2');
testCase.verifyFalse(isfolder(cacheFolder), ...
    'Mock matrix created a repository Python cache.');
end
