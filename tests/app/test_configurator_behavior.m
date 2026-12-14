classdef test_configurator_behavior < matlab.unittest.TestCase
    properties
        App
    end

    properties (TestParameter)
        issueRoute = struct( ...
            'common', struct('code', 'COMMON', ...
                'field', 'project.common.network.ip', ...
                'main', 'Project', 'child', ''), ...
            'instance', struct('code', 'INSTANCE', ...
                'field', 'project.instances(1).display_name', ...
                'main', 'Instances', 'child', ''), ...
            'sci', struct('code', 'SCI_RX_GPIO_REQUIRED', ...
                'field', 'project.instances(1).iodevice.settings.rx_gpio', ...
                'main', 'Instances', 'child', 'IoDevice'), ...
            'inputs', struct('code', 'INPUT', ...
                'field', 'project.instances(1).inputs(1).name', ...
                'main', 'Inputs / Outputs', 'child', 'Inputs'), ...
            'outputs', struct('code', 'OUTPUT', ...
                'field', 'project.instances(1).outputs(1).name', ...
                'main', 'Inputs / Outputs', 'child', 'Outputs'), ...
            'preview', struct('code', 'APP_PREVIEW_PROVIDER_UNAVAILABLE', ...
                'field', 'preview', 'main', 'Generation Preview', 'child', ''), ...
            'interface', struct('code', 'INTERFACE_HASH', ...
                'field', 'project.report', ...
                'main', 'Issues / Interface', ...
                'child', 'Interface Hash / Memory'))
    end

    methods (TestClassSetup)
        function addAppFolder(testCase)
            root = fileparts(fileparts(fileparts(mfilename('fullpath'))));
            testCase.applyFixture(matlab.unittest.fixtures.PathFixture( ...
                fullfile(root, 'app')));
        end
    end

    methods (TestMethodSetup)
        function createApp(testCase)
            testCase.App = create_hidden_app(testCase);
            testCase.addTeardown(@() delete(testCase.App));
        end
    end

    methods (Test)
        function testConstruction(testCase)
            testCase.verifyTrue(isvalid(testCase.App));
            testCase.verifyTrue(isvalid(testCase.App.UIFigure));
        end

        function testIoDeviceControlContracts(testCase)
            iodevice = find_one_by_tag(testCase, testCase.App.UIFigure, ...
                'IoDeviceTypeField');
            module = find_one_by_tag(testCase, testCase.App.UIFigure, ...
                'SciModuleField');
            baud = find_one_by_tag(testCase, testCase.App.UIFigure, ...
                'SciBaudField');
            udpPort = find_one_by_tag(testCase, testCase.App.UIFigure, ...
                'W5300UdpPortField');

            testCase.verifyEqual(iodevice.ItemsData, ...
                {'w5300_tcp', 'w5300_udp', 'sci'});
            testCase.verifyEqual(iodevice.Value, 'w5300_tcp');
            testCase.verifyEqual(udpPort.Value, 5000);
            testCase.verifyEqual(module.ItemsData, ...
                {'', 'SCI-A', 'SCI-B', 'SCI-C', 'SCI-D'});
            testCase.verifyEqual(baud.ItemsData, ...
                [9600 19200 38400 57600 115200]);
        end

        function testStableTags(testCase)
            tags = {'InstanceDetailTabGroup', 'InstanceGeneralTab', ...
                'InstanceIoDeviceTab', 'InstanceAlgorithmTab', ...
                'W5300SocketField', 'W5300TcpPortField', ...
                'W5300UdpSocketField', 'W5300UdpPortField', ...
                'SciActualBaudField', 'SciBaudErrorField', ...
                'SciRxGpioField', 'SciTxGpioField', 'SciCtrlGpioField', ...
                'ProjectSciClockField', 'GenerationPreviewInstanceContext'};
            counts = cellfun(@(tag) numel(findall( ...
                testCase.App.UIFigure, 'Tag', tag)), tags);
            testCase.verifyEqual(counts, ones(size(tags)));
            testCase.verifyEmpty(findall(testCase.App.UIFigure, ...
                'Tag', 'SciPinGroupField'));
        end

        function testConstructionPreservesEnvironment(testCase)
            originalFolder = pwd;
            originalPath = path;
            app = create_hidden_app(testCase);
            cleanup = onCleanup(@() delete(app));
            testCase.verifyEqual(pwd, originalFolder);
            testCase.verifyEqual(path, originalPath);
            clear cleanup
        end

        function testConstructionCreatesNoFiles(testCase)
            created = construction_artifacts(testCase);
            testCase.verifyEmpty(created);
        end

        function testIssueNavigation(testCase, issueRoute)
            [mainTitle, childTitle] = select_issue(testCase.App.UIFigure, issueRoute);
            testCase.verifyEqual(mainTitle, issueRoute.main);
            testCase.verifyEqual(childTitle, issueRoute.child);
        end
    end
end

function value = find_one_by_tag(testCase, figure, tag)
values = findall(figure, 'Tag', tag);
testCase.assertNumElements(values, 1);
value = values(1);
end

function app = create_hidden_app(testCase)
try
    app = C2837xBlockConfigurator(struct( ...
        'visible', 'off', 'preview_provider', []));
catch cause
    testCase.assumeFail(sprintf('uifigure unavailable: %s', cause.message));
end
end

function group = main_tab_group(figure)
groups = findall(figure, 'Type', 'uitabgroup');
expected = sort({'Project', 'Instances', 'Inputs / Outputs', ...
    'Issues / Interface', 'Generation Preview'});
matches = arrayfun(@(value) isequal(sort(direct_tab_titles(value)), expected), groups);
group = groups(matches);
end

function titles = direct_tab_titles(group)
children = group.Children;
tabs = children(arrayfun(@(value) isa(value, 'matlab.ui.container.Tab'), children));
titles = {tabs.Title};
end

function table = find_table(figure, columns)
tables = findall(figure, 'Type', 'uitable');
matches = arrayfun(@(value) isequal(string(value.ColumnName(:)), ...
    string(columns(:))), tables);
table = tables(matches);
end

function created = construction_artifacts(testCase)
folder = tempname;
mkdir(folder);
testCase.addTeardown(@() rmdir(folder, 's'));
originalFolder = pwd;
cleanupFolder = onCleanup(@() cd(originalFolder));
cd(folder);
before = {dir(folder).name};
app = create_hidden_app(testCase);
delete(app);
after = {dir(folder).name};
created = setdiff(after, before);
clear cleanupFolder
end

function [mainTitle, childTitle] = select_issue(figure, route)
issueTable = find_table(figure, ...
    {'Severity', 'Code', 'Instance', 'Field', 'File', 'Message'});
issueTable.Data = {'Error', route.code, 1, route.field, '', 'message'};
issueTable.CellSelectionCallback(issueTable, struct('Indices', [1 1]));
main = main_tab_group(figure);
mainTitle = main.SelectedTab.Title;
childTitle = '';
if ~isempty(route.child)
    nested = findall(main.SelectedTab, 'Type', 'uitabgroup');
    childTitle = nested(1).SelectedTab.Title;
end
end
