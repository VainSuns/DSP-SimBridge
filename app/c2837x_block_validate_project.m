function issues = c2837x_block_validate_project(project, mode)
%C2837X_BLOCK_VALIDATE_PROJECT Return all independently discoverable issues.

if nargin < 2
    mode = 'full';
end
mode = char(string(mode));
if ~any(strcmp(mode, {'instant', 'full'}))
    error('C2837xBlock:Validation:InvalidMode', ...
        'Mode must be instant or full.');
end
issues = empty_issues();
try
    c2837x_block_validate_project_structure(project);
catch cause
    issues(end + 1) = make_issue('Error', 'PROJECT_STRUCTURE_INVALID', ...
        cause.message, 'project', 0, '');
    return;
end

if ~strcmp(project.common.dsp_model, 'TMS320F28377D')
    add('Error', 'DSP_MODEL_UNSUPPORTED', 'Unsupported DSP model.', ...
        'project.common.dsp_model', 0, '');
end
if ~strcmp(project.common.package, 'PTP')
    add('Error', 'PACKAGE_UNSUPPORTED', 'Package must be PTP.', ...
        'project.common.package', 0, '');
end
if ~any(strcmp(project.common.abi, {'eabi', 'coffabi'}))
    add('Error', 'ABI_UNSUPPORTED', 'ABI must be eabi or coffabi.', ...
        'project.common.abi', 0, '');
end

if any(arrayfun(@(instance) any(strcmp(char(instance.iodevice.type), ...
        {'w5300_tcp', 'w5300_udp'})), project.instances))
    validate_network();
end
validate_output_strings();
if isempty(project.instances)
    add('Error', 'PROJECT_HAS_NO_INSTANCES', ...
        'A previewable project requires at least one instance.', ...
        'project.instances', 0, '');
end

validNames = false(1, numel(project.instances));
typedPrefixes = cell(1, numel(project.instances));
iodeviceDefinitions = cell(1, numel(project.instances));
claimPrototype = struct('scope', '', 'kind', '', 'key', '', ...
    'exclusive', false, 'duplicate_code', '', 'duplicate_message', '', ...
    'field_path', '', 'instance_index', 0);
resourceClaims = repmat(claimPrototype, 1, 0);
for instanceIndex = 1:numel(project.instances)
    validate_instance(project.instances(instanceIndex), instanceIndex);
end
platformClaims = c2837x_block_get_platform_reserved_resources(project);
resourceClaims = [platformClaims resourceClaims];
validate_iodevice_counts();
validate_unique_resources();

if strcmp(mode, 'full')
    validate_output_filesystem();
    for instanceIndex = 1:numel(project.instances)
        validate_external_source(project.instances(instanceIndex), instanceIndex);
    end
end

    function add(severity, code, message, fieldPath, instanceIndex, filePath)
        issues(end + 1) = make_issue(severity, code, message, ...
            fieldPath, instanceIndex, filePath);
    end

    function validate_network()
        network = project.common.network;
        mac = network.mac;
        if ~isnumeric(mac) || ~isreal(mac) || numel(mac) ~= 6 || ...
                any(~isfinite(mac)) || any(mac ~= fix(mac)) || ...
                any(mac < 0 | mac > 255)
            add('Error', 'MAC_INVALID', 'MAC must contain exactly six octets.', ...
                'project.common.network.mac', 0, '');
        elseif all(mac == 0)
            add('Error', 'MAC_ALL_ZERO', 'MAC must not be all zero.', ...
                'project.common.network.mac', 0, '');
        elseif all(mac == 255)
            add('Error', 'MAC_BROADCAST', 'Broadcast MAC is not allowed.', ...
                'project.common.network.mac', 0, '');
        elseif bitand(uint16(mac(1)), uint16(1)) ~= 0
            add('Error', 'MAC_MULTICAST', 'MAC must be unicast.', ...
                'project.common.network.mac', 0, '');
        end

        [valid, octets] = parse_ipv4(network.ip);
        if ~valid
            add('Error', 'IP_INVALID', 'IP must be dotted decimal IPv4.', ...
                'project.common.network.ip', 0, '');
        elseif all(octets == 0)
            add('Error', 'IP_ALL_ZERO', 'Project IP must not be 0.0.0.0.', ...
                'project.common.network.ip', 0, '');
        elseif all(octets == 255)
            add('Error', 'IP_BROADCAST', 'Project IP must not be broadcast.', ...
                'project.common.network.ip', 0, '');
        end

        [valid, ~] = parse_ipv4(network.gateway);
        if ~valid
            add('Error', 'GATEWAY_INVALID', 'Gateway must be dotted decimal IPv4.', ...
                'project.common.network.gateway', 0, '');
        end

        [valid, octets] = parse_ipv4(network.subnet);
        if ~valid
            add('Error', 'SUBNET_INVALID', 'Subnet must be dotted decimal IPv4.', ...
                'project.common.network.subnet', 0, '');
        elseif all(octets == 0) || ~is_contiguous_mask(octets)
            add('Error', 'SUBNET_NONCONTIGUOUS', ...
                'Subnet must be a nonzero contiguous mask.', ...
                'project.common.network.subnet', 0, '');
        end
    end

    function validate_output_strings()
        dspRoot = project.output.dsp_root;
        sfunRoot = project.output.sfun_root;
        if isempty(dspRoot)
            add('Error', 'DSP_ROOT_REQUIRED', 'DSP output root is required.', ...
                'project.output.dsp_root', 0, '');
        end
        if isempty(sfunRoot)
            add('Error', 'SFUN_ROOT_REQUIRED', 'S-Function output root is required.', ...
                'project.output.sfun_root', 0, '');
        end
        if ~isempty(dspRoot) && ~isempty(sfunRoot)
            if paths_equal(dspRoot, sfunRoot)
                add('Error', 'OUTPUT_ROOTS_EQUAL', ...
                    'Output roots must be different.', 'project.output', 0, '');
            elseif is_descendant(dspRoot, sfunRoot)
                add('Error', 'DSP_ROOT_CONTAINS_SFUN_ROOT', ...
                    'DSP output root must not contain the S-Function root.', ...
                    'project.output', 0, '');
            elseif is_descendant(sfunRoot, dspRoot)
                add('Error', 'SFUN_ROOT_CONTAINS_DSP_ROOT', ...
                    'S-Function output root must not contain the DSP root.', ...
                    'project.output', 0, '');
            end
        end
    end

    function validate_instance(instance, index)
        prefix = sprintf('project.instances(%u)', index);
        if ~is_nonempty_text(instance.display_name)
            add('Error', 'DISPLAY_NAME_REQUIRED', 'Display name is required.', ...
                [prefix '.display_name'], index, '');
        end
        [validNames(index), message] = c2837x_block_validate_name( ...
            instance.internal_name, {});
        if ~validNames(index)
            add('Error', 'INTERNAL_NAME_INVALID', message, ...
                [prefix '.internal_name'], index, '');
        else
            names = c2837x_block_build_instance_c_names(instance.internal_name);
            typedPrefixes{index} = names.typed_prefix;
        end
        [definition, found] = c2837x_block_get_iodevice_definition( ...
            instance.iodevice.type);
        if ~found
            add('Error', 'IODEVICE_UNSUPPORTED', ...
                sprintf('IoDevice type "%s" is unsupported.', ...
                char(instance.iodevice.type)), [prefix '.iodevice.type'], index, '');
        else
            iodeviceDefinitions{index} = definition;
            settingsIssues = definition.validate_settings( ...
                instance.iodevice.settings, index);
            for issueIndex = 1:numel(settingsIssues)
                value = settingsIssues(issueIndex);
                add(value.severity, value.code, value.message, ...
                    value.field_path, value.instance_index, value.file_path);
            end
            resourceClaims = [resourceClaims ...
                definition.collect_resource_claims( ...
                instance.iodevice.settings, index)];
        end
        if ~is_positive_finite_scalar(instance.sample_time_sec)
            add('Error', 'SAMPLE_TIME_INVALID', 'Sample time must be finite and positive.', ...
                [prefix '.sample_time_sec'], index, '');
        end

        inputOctets = validate_variables(instance.inputs, 'inputs', prefix, index);
        outputOctets = validate_variables(instance.outputs, 'outputs', prefix, index);
        validate_payload(instance.max_payload_size_bytes, inputOctets, ...
            outputOctets, prefix, index);
        validate_algorithm(instance.algorithm, prefix, index);
    end

    function octets = validate_variables(variables, label, prefix, index)
        octets = 0;
        if isempty(variables)
            add('Error', ['NO_' upper(label)], ...
                ['At least one ' label(1:end-1) ' is required.'], ...
                [prefix '.' label], index, '');
            octets = NaN;
            return;
        end
        names = {};
        sizes = struct('int16', 2, 'uint16', 2, 'int32', 4, ...
            'uint32', 4, 'single', 4, 'double', 8);
        for variableIndex = 1:numel(variables)
            variable = variables(variableIndex);
            variablePath = sprintf('%s.%s(%u)', prefix, label, variableIndex);
            [valid, message] = c2837x_block_validate_name(variable.name, names);
            if ~valid
                add('Error', 'VARIABLE_NAME_INVALID', message, ...
                    [variablePath '.name'], index, '');
            else
                names{end + 1} = char(variable.name); %#ok<AGROW>
            end
            type = char(variable.type);
            if ~isfield(sizes, type)
                add('Error', 'VARIABLE_TYPE_UNSUPPORTED', ...
                    'Variable type is unsupported or has incorrect case.', ...
                    [variablePath '.type'], index, '');
                continue;
            end
            dim = variable.dim;
            if ~is_positive_integer_scalar(dim)
                add('Error', 'VARIABLE_DIM_INVALID', ...
                    'Variable dim must be a finite positive integer scalar.', ...
                    [variablePath '.dim'], index, '');
                continue;
            end
            if dim > (realmax - octets) / sizes.(type)
                add('Error', 'VARIABLE_SIZE_OVERFLOW', ...
                    'Variable size is too large to calculate safely.', ...
                    [variablePath '.dim'], index, '');
                octets = NaN;
            elseif ~isnan(octets)
                octets = octets + double(dim) * sizes.(type);
            end
        end
        % Inputs and outputs share one name scope; outputs recheck against inputs.
        if strcmp(label, 'outputs')
            inputNames = {project.instances(index).inputs.name};
            for variableIndex = 1:numel(variables)
                [valid, message] = c2837x_block_validate_name( ...
                    variables(variableIndex).name, inputNames);
                if ~valid
                    add('Error', 'VARIABLE_NAME_CONFLICT', message, ...
                        sprintf('%s.outputs(%u).name', prefix, variableIndex), index, '');
                end
            end
        end
    end

    function validate_payload(limit, inputOctets, outputOctets, prefix, index)
        fieldPath = [prefix '.max_payload_size_bytes'];
        if ~is_positive_integer_scalar(limit)
            add('Error', 'MAX_PAYLOAD_INVALID', ...
                'Maximum payload must be a finite positive integer.', fieldPath, index, '');
            return;
        end
        if mod(double(limit), 2) ~= 0
            add('Error', 'MAX_PAYLOAD_ODD', 'Maximum payload must be even.', fieldPath, index, '');
        end
        if limit > 65534
            add('Error', 'MAX_PAYLOAD_TOO_LARGE', ...
                'Maximum payload must not exceed 65534 wire octets.', fieldPath, index, '');
        end
        if strcmp(char(project.instances(index).iodevice.type), 'w5300_udp') && ...
                double(limit) > 1468
            add('Error', 'UDP_MAX_PAYLOAD_TOO_LARGE', ...
                'UDP maximum payload must not exceed 1468 wire octets.', ...
                fieldPath, index, '');
        end
        required = max([6, 4 + inputOctets, 4 + outputOctets]);
        if ~isnan(required) && double(limit) < required
            add('Error', 'MAX_PAYLOAD_TOO_SMALL', ...
                sprintf('Maximum payload must be at least %.0f wire octets.', required), ...
                fieldPath, index, '');
        end
    end

    function validate_algorithm(algorithm, prefix, index)
        path = algorithm.source_path;
        fieldPath = [prefix '.algorithm.source_path'];
        if ~any(strcmp(algorithm.mode, ...
                {'generated_example', 'external_copy', 'external_reference'}))
            add('Error', 'ALGORITHM_MODE_INVALID', 'Algorithm mode is invalid.', ...
                [prefix '.algorithm.mode'], index, '');
        elseif strcmp(algorithm.mode, 'generated_example') && ~isempty(path)
            add('Error', 'GENERATED_ALGORITHM_HAS_SOURCE', ...
                'generated_example requires an empty source path.', fieldPath, index, path);
        elseif ~strcmp(algorithm.mode, 'generated_example') && isempty(path)
            add('Error', 'EXTERNAL_ALGORITHM_SOURCE_REQUIRED', ...
                'External algorithm mode requires a source path.', fieldPath, index, '');
        end
        if strcmp(algorithm.mode, 'external_reference')
            add('Information', 'EXTERNAL_REFERENCE_NOT_COPIED', ...
                'The file is not copied to DSP output; add it to the CCS project.', ...
                fieldPath, index, path);
        end
    end

    function validate_iodevice_counts()
        countedTypes = {};
        for index = 1:numel(iodeviceDefinitions)
            if isempty(iodeviceDefinitions{index}) || ...
                    any(strcmp(countedTypes, iodeviceDefinitions{index}.type))
                continue;
            end
            definition = iodeviceDefinitions{index};
            count = sum(cellfun(@(value) ~isempty(value) && ...
                strcmp(value.type, definition.type), iodeviceDefinitions));
            if count > definition.max_instance_count
                add('Error', 'IODEVICE_INSTANCE_LIMIT_EXCEEDED', ...
                    sprintf(['IoDevice type "%s" has %u configured instances; ' ...
                    'the allowed count is %g.'], definition.type, count, ...
                    definition.max_instance_count), 'project.instances', 0, '');
            end
            countedTypes{end + 1} = definition.type; %#ok<AGROW>
        end
    end

    function validate_unique_resources()
        for later = 2:numel(project.instances)
            for earlier = 1:later - 1
                if validNames(later) && validNames(earlier) && strcmpi( ...
                        project.instances(later).internal_name, ...
                        project.instances(earlier).internal_name)
                    add('Error', 'INTERNAL_NAME_DUPLICATE', ...
                        'Internal name is already used.', ...
                        sprintf('project.instances(%u).internal_name', later), later, '');
                    validNames(later) = false;
                end
            end
        end
        for later = 2:numel(project.instances)
            for earlier = 1:later - 1
                if validNames(later) && validNames(earlier) && strcmp( ...
                        typedPrefixes{later}, typedPrefixes{earlier})
                    add('Error', 'GENERATED_C_NAME_CONFLICT', sprintf([ ...
                        'Internal names "%s" and "%s" generate the same ' ...
                        'strong-type and callback prefix "%s".'], ...
                        project.instances(earlier).internal_name, ...
                        project.instances(later).internal_name, ...
                        typedPrefixes{later}), ...
                        sprintf('project.instances(%u).internal_name', later), ...
                        later, '');
                    validNames(later) = false;
                end
            end
        end
        accepted = repmat(claimPrototype, 1, 0);
        for index = 1:numel(resourceClaims)
            current = resourceClaims(index);
            duplicate = current.exclusive && any(arrayfun(@(prior) ...
                prior.exclusive && strcmp(prior.scope, current.scope) && ...
                strcmp(prior.kind, current.kind) && strcmp(prior.key, current.key), ...
                accepted));
            if duplicate
                add('Error', current.duplicate_code, current.duplicate_message, ...
                    current.field_path, current.instance_index, '');
            else
                accepted(end + 1) = current; %#ok<AGROW>
            end
        end
    end

    function validate_output_filesystem()
        dspFolders = {'core', 'platform', 'project', 'instances'};
        if any(arrayfun(@(instance) any(strcmp(char(instance.iodevice.type), ...
                {'w5300_tcp', 'w5300_udp'})), project.instances))
            dspFolders{end + 1} = 'w5300';
        end
        if any(arrayfun(@(instance) strcmp(char(instance.iodevice.type), ...
                'sci'), project.instances))
            dspFolders{end + 1} = 'sci';
        end
        check_root(project.output.dsp_root, 'project.output.dsp_root', ...
            dspFolders, 0);
        instanceFolders = {project.instances.internal_name};
        check_root(project.output.sfun_root, 'project.output.sfun_root', ...
            instanceFolders, 0);
    end

    function check_root(root, fieldPath, requiredChildren, index)
        if isempty(root)
            return;
        end
        if isfile(root)
            add('Error', 'OUTPUT_ROOT_IS_FILE', ...
                'Output root is occupied by a file.', fieldPath, index, root);
            return;
        end
        if isfolder(root)
            readable = path_is_readable(root);
            writable = path_is_writable(root);
            if ~readable
                add('Error', 'OUTPUT_ROOT_NOT_READABLE', ...
                    'Output root is not readable.', fieldPath, index, root);
            end
            if ~writable
                add('Error', 'OUTPUT_ROOT_NOT_WRITABLE', ...
                    'Output root is not writable.', fieldPath, index, root);
            end
            if readable
                try
                    entries = dir(root);
                    if any(~ismember({entries.name}, {'.', '..'}))
                        add('Warning', 'OUTPUT_ROOT_NONEMPTY', ...
                            'Directory may contain another project or old generated files; ownership is not inferred.', ...
                            fieldPath, index, root);
                    end
                catch
                    add('Error', 'OUTPUT_ROOT_ENUMERATION_FAILED', ...
                        'Output root contents could not be enumerated.', ...
                        fieldPath, index, root);
                end
            end
        else
            ancestor = nearest_existing_parent(root);
            if isempty(ancestor) || ~isfolder(ancestor)
                add('Error', 'OUTPUT_PARENT_INVALID', ...
                    'Nearest existing output parent must be a directory.', ...
                    fieldPath, index, root);
            else
                readable = path_is_readable(ancestor);
                writable = path_is_writable(ancestor);
                if ~readable
                    add('Error', 'OUTPUT_PARENT_NOT_READABLE', ...
                        'Nearest existing output parent is not readable.', ...
                        fieldPath, index, root);
                end
                if ~writable
                    add('Error', 'OUTPUT_PARENT_NOT_WRITABLE', ...
                        'Nearest existing output parent is not writable.', ...
                        fieldPath, index, root);
                end
                if readable && writable
                    add('Information', 'OUTPUT_ROOT_WILL_CREATE', ...
                        'Output root does not exist and will be created during generation.', ...
                        fieldPath, index, root);
                end
            end
        end
        for childIndex = 1:numel(requiredChildren)
            child = fullfile(root, requiredChildren{childIndex});
            if isfile(child)
                add('Error', 'REQUIRED_DIRECTORY_IS_FILE', ...
                    'A file occupies a required output directory.', fieldPath, index, child);
            end
        end
    end

    function validate_external_source(instance, index)
        if ~any(strcmp(instance.algorithm.mode, {'external_copy', 'external_reference'})) || ...
                isempty(instance.algorithm.source_path)
            return;
        end
        path = instance.algorithm.source_path;
        fieldPath = sprintf('project.instances(%u).algorithm.source_path', index);
        try
            c2837x_block_resolve_external_algorithm_source(path);
        catch cause
            [code, message] = external_source_issue(cause);
            add('Error', code, message, fieldPath, index, path);
        end
    end
end

function [valid, octets] = parse_ipv4(value)
octets = [];
if ~(ischar(value) && (isrow(value) || isempty(value))) && ...
        ~(isstring(value) && isscalar(value))
    valid = false;
    return;
end
tokens = regexp(char(value), '^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$', 'tokens', 'once');
if isempty(tokens)
    valid = false;
    return;
end
octets = cellfun(@(token) sscanf(token, '%u'), tokens);
valid = all(octets <= 255);
end

function tf = is_contiguous_mask(octets)
bits = dec2bin(octets, 8).';
bits = bits(:).';
tf = isempty(strfind(bits, '01')); %#ok<STREMP>
end

function [code, message] = external_source_issue(cause)
prefix = 'C2837xBlock:AlgorithmSource:';
if startsWith(cause.identifier, prefix)
    reason = extractAfter(cause.identifier, strlength(prefix));
else
    reason = "IdentityUnknown";
end
mapping = struct( ...
    'Missing', 'ALGORITHM_SOURCE_MISSING', ...
    'IsDirectory', 'ALGORITHM_SOURCE_IS_DIRECTORY', ...
    'ExtensionInvalid', 'ALGORITHM_SOURCE_EXTENSION_INVALID', ...
    'IdentityUnknown', 'ALGORITHM_SOURCE_IDENTITY_UNKNOWN', ...
    'Unreadable', 'ALGORITHM_SOURCE_UNREADABLE', ...
    'ReadFailed', 'ALGORITHM_SOURCE_UNREADABLE', ...
    'SymbolicLink', 'ALGORITHM_SOURCE_IS_SYMBOLIC_LINK', ...
    'NotRegularFile', 'ALGORITHM_SOURCE_NOT_REGULAR_FILE', ...
    'InvalidPath', 'ALGORITHM_SOURCE_PATH_INVALID');
reason = char(reason);
if isfield(mapping, reason)
    code = mapping.(reason);
    message = cause.message;
else
    code = 'ALGORITHM_SOURCE_IDENTITY_UNKNOWN';
    message = 'External algorithm source identity could not be determined.';
end
end

function ancestor = nearest_existing_parent(path)
ancestor = path;
while ~isempty(ancestor) && ~isfolder(ancestor) && ~isfile(ancestor)
    parent = fileparts(ancestor);
    if strcmp(parent, ancestor)
        ancestor = '';
        return;
    end
    ancestor = parent;
end
end

function tf = path_is_readable(path)
try
    file = java.io.File(path);
    tf = java.nio.file.Files.isReadable(file.toPath());
catch
    tf = false;
end
end

function tf = path_is_writable(path)
try
    file = java.io.File(path);
    tf = java.nio.file.Files.isWritable(file.toPath());
catch
    tf = false;
end
end

function tf = paths_equal(left, right)
if ispc
    tf = strcmpi(left, right);
else
    tf = strcmp(left, right);
end
end

function tf = is_descendant(parent, child)
if paths_equal(parent, child)
    tf = false;
    return;
end
if endsWith(parent, filesep)
    prefix = parent;
else
    prefix = [parent filesep];
end
if ispc
    tf = startsWith(child, prefix, 'IgnoreCase', true);
else
    tf = startsWith(child, prefix);
end
end

function tf = is_nonempty_text(value)
tf = ((ischar(value) && isrow(value)) || ...
    (isstring(value) && isscalar(value))) && ~isempty(char(value));
end

function tf = is_positive_finite_scalar(value)
tf = isnumeric(value) && isscalar(value) && isreal(value) && ...
    isfinite(value) && value > 0;
end

function tf = is_positive_integer_scalar(value)
tf = is_positive_finite_scalar(value) && value == fix(value);
end

function value = make_issue(severity, code, message, fieldPath, instanceIndex, filePath)
value = struct('severity', severity, 'code', code, 'message', message, ...
    'field_path', fieldPath, 'instance_index', instanceIndex, 'file_path', filePath);
end

function issues = empty_issues()
issues = struct('severity', {}, 'code', {}, 'message', {}, ...
    'field_path', {}, 'instance_index', {}, 'file_path', {});
end
