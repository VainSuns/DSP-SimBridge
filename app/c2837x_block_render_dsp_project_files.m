function rendered = c2837x_block_render_dsp_project_files(project)
%C2837X_BLOCK_RENDER_DSP_PROJECT_FILES Render deterministic project C files.

c2837x_block_validate_project_structure(project);
model = c2837x_block_build_dsp_output_model(project);
platformConfig = model.platform_config;
header = sprintf([ ...
    '#ifndef PIL_PROJECT_H\n' ...
    '#define PIL_PROJECT_H\n\n' ...
    '/*\n' ...
    ' * AUTO-GENERATED FILE\n' ...
    ' * Manual changes will be overwritten.\n' ...
    ' */\n\n' ...
    '#define PIL_PLATFORM_HAS_W5300  %uu\n' ...
    '#define PIL_PLATFORM_HAS_SCI    %uu\n' ...
    '#define PIL_PLATFORM_CONFIG_EXTERN\n' ...
    '#define PIL_EXPECTED_CORE_API_VERSION  3u\n' ...
    '#include "pil.h"\n\n'], ...
    double(platformConfig.use_w5300), ...
    double(~isempty(platformConfig.sci_descriptors)));
source = [ ...
    '#define PIL_EXPECTED_CORE_API_VERSION  3u' newline ...
    '#include "pil_internal.h"' newline ...
    '#include "f28377d_platform.h"'];
source = [source newline];
supportIdentities = {};
includes = {};
sourceSupport = {};
for index = 1:numel(project.instances)
    [definition, found] = c2837x_block_get_iodevice_definition( ...
        project.instances(index).iodevice.type);
    if ~found
        error('C2837xBlock:IoDevice:Unsupported', ...
            'Cannot render unsupported IoDevice type "%s".', ...
            char(project.instances(index).iodevice.type));
    end
    identity = project_support_identity(definition.type);
    if ~any(strcmp(supportIdentities, identity))
        support = definition.render_project_support(project);
        supportIdentities{end + 1} = identity; %#ok<AGROW>
        includes = [includes support.includes]; %#ok<AGROW>
        sourceSupport{numel(supportIdentities)} = support.source; %#ok<AGROW>
    end
end
includes = unique(includes, 'stable');
for index = 1:numel(includes)
    source = [source sprintf('#include "%s"\n', includes{index})]; %#ok<AGROW>
end
for index = 1:numel(project.instances)
    name = valid_name(project.instances(index).internal_name);
    header = [header sprintf('extern Pil g_%s;\n', name)]; %#ok<AGROW>
end
header = [header sprintf('\n#endif /* PIL_PROJECT_H */\n')];
source = [source newline];
source = [source platform_config_source(platformConfig) newline]; %#ok<AGROW>
for index = 1:numel(sourceSupport)
    source = [source sourceSupport{index} newline]; %#ok<AGROW>
end
for index = 1:numel(project.instances)
    name = valid_name(project.instances(index).internal_name);
    source = [source sprintf([ ...
        'extern const Pil_Config\n' ...
        '    c2837x_block_%s_config;\n\n'], name)]; %#ok<AGROW>
end
for index = 1:numel(project.instances)
    name = valid_name(project.instances(index).internal_name);
    source = [source sprintf([ ...
        'Pil g_%s =\n' ...
        '    PIL_INSTANCE_INITIALIZER(\n' ...
        '        &c2837x_block_%s_config);\n'], name, name)]; %#ok<AGROW>
    if index < numel(project.instances)
        source = [source newline]; %#ok<AGROW>
    end
end
rendered = struct('header_bytes', text_bytes(header), ...
    'source_bytes', text_bytes(source));
end

function identity = project_support_identity(type)
% W5300 TCP and UDP share one project-level support contract.
if any(strcmp(type, {'w5300_tcp', 'w5300_udp'}))
    identity = 'w5300';
else
    identity = type;
end
end

function text = platform_config_source(platformConfig)
descriptorCount = numel(platformConfig.sci_descriptors);
useW5300 = double(platformConfig.use_w5300);
fields = {};
if useW5300 ~= 0
    fields{end + 1} = '    1u'; %#ok<AGROW>
end
if descriptorCount ~= 0
    fields{end + 1} = sprintf( ...
        '    { c2837x_block_project_sci_descriptors, %uu }', ...
        descriptorCount); %#ok<AGROW>
end
text = sprintf([ ...
    '%s' ...
    'const F28377dPlatformConfig\n' ...
    '    f28377d_platform_config =\n' ...
    '{\n' ...
    '%s\n' ...
    '};\n'], ...
    sci_declaration(platformConfig), strjoin(fields, sprintf(',\n')));
end

function text = sci_declaration(platformConfig)
if isempty(platformConfig.sci_descriptors)
    text = '';
else
    text = sprintf([ ...
        'extern const F28377dSciDescriptor\n' ...
        '    c2837x_block_project_sci_descriptors[];\n\n']);
end
end

function name = valid_name(value)
[valid, message] = c2837x_block_validate_name(value, {});
if ~valid
    error('C2837xBlock:DspProject:InvalidInstanceName', '%s', message);
end
name = char(value);
end

function bytes = text_bytes(text)
text = strrep(text, [char(13) newline], newline);
text = strrep(text, char(13), newline);
while ~isempty(text) && text(end) == newline
    text(end) = [];
end
bytes = reshape(uint8(unicode2native([text newline], 'UTF-8')), 1, []);
end
