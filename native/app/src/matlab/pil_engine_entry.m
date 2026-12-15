% Private workbench wrapper. Keep the user's base workspace unchanged.
pil_engine_build_local();

function pil_engine_build_local()
stage = fileparts(mfilename('fullpath'));
target = fullfile(fileparts(stage), ['@NAME@_sfun.' mexext]);
[~, loaded] = inmem('-completenames');
for i = 1:numel(loaded)
    [~, name] = fileparts(loaded{i});
    if strcmpi(name, '@NAME@_sfun')
        if ~strcmpi(loaded{i}, target)
            error('PIL:ForeignMexLoaded', 'Another project has loaded %s', loaded{i});
        end
        clear @NAME@_sfun
    end
end
originalPath = path;
originalDir = pwd;
restorePath = onCleanup(@() path(originalPath));
restoreDir = onCleanup(@() cd(originalDir));
run(fullfile(stage, 'build_@NAME@_sfun.m'));
end
