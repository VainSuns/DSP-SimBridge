param(
    [Parameter(Mandatory=$true)][string]$SdkRoot,
    [Parameter(Mandatory=$true)][string]$CompilerRoot,
    [Parameter(Mandatory=$true)][string]$ProjectRoot,
    [string]$XdcRoot,
    [string]$OutputDirectory,
    [string[]]$AdditionalSources=@(),
    [string[]]$IncludeDirectories=@()
)
# Repository-only offline check. Use the same sources and search paths as CCS.
$ErrorActionPreference='Stop'
$ProjectRoot=(Resolve-Path -LiteralPath $ProjectRoot).Path
if (!$XdcRoot) { $XdcRoot=Join-Path (Split-Path (Split-Path (Split-Path (Split-Path $CompilerRoot)))) 'xdctools_3_60_02_34_core' }
if (!$OutputDirectory) {
    # Keep XDC-generated sources outside the CCS linked folder.
    $OutputDirectory=Join-Path ([IO.Path]::GetTempPath()) ('pil-c6655-'+[guid]::NewGuid().ToString('N'))
}
$ndk=Join-Path $SdkRoot 'ndk_3_61_01_01/packages'
$pdk=Join-Path $SdkRoot 'pdk_c665x_2_0_16/packages'
$bios=Join-Path $SdkRoot 'bios_6_76_03_01/packages'
$compiler=Join-Path $CompilerRoot 'bin/cl6x.exe'
$xs=Join-Path $XdcRoot 'xs.exe'
foreach($required in @($ndk,$pdk,$bios,$compiler,$xs)) {
    if(!(Test-Path -LiteralPath $required)){ throw "Missing TI dependency: $required" }
}
New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
$OutputDirectory=(Resolve-Path -LiteralPath $OutputDirectory).Path
$config=Join-Path $OutputDirectory 'configPkg'
$cfg=Join-Path $ProjectRoot 'project/c6655.cfg'
$manifest=Join-Path $ProjectRoot 'sources.json'
foreach($required in @($cfg,$manifest)) {
    if(!(Test-Path -LiteralPath $required -PathType Leaf)){ throw "Missing generated resource: $required" }
}
$oldLocation=Get-Location
try {
    Set-Location -LiteralPath $OutputDirectory
    & $xs "--xdcpath=$bios;$bios/ti/posix/ccs;$ndk;$pdk" xdc.tools.configuro -o $config -t ti.targets.elf.C66 -p ti.platforms.evm6657 -r release -c $CompilerRoot $cfg
    if($LASTEXITCODE -ne 0){throw 'XDC configuration failed'}
    # configPkg/compiler.opt already supplies the SDK package roots.
    $includes=@($ProjectRoot,(Join-Path $ProjectRoot 'core'),(Join-Path $ProjectRoot 'instances'),(Join-Path $ProjectRoot 'custom'),(Join-Path $pdk 'ti/csl'))
    $sourcePaths=@(Get-Content -Raw -Encoding UTF8 -LiteralPath $manifest | ConvertFrom-Json)
    $sources=@($sourcePaths | ForEach-Object {
        $path=if([IO.Path]::IsPathRooted($_)){$_}else{Join-Path $ProjectRoot $_}
        Get-Item -LiteralPath $path
    })
    if(!$sources.Count){throw 'No generated C sources found'}
    $sources+=@($AdditionalSources | ForEach-Object { Get-Item -LiteralPath $_ })
    $includes+=$IncludeDirectories
    $objects=@()
    $index=0
    foreach($source in $sources) {
        $objectName="$($source.BaseName)_$index.obj"
        $obj=Join-Path $OutputDirectory $objectName
        $arguments=@('-mv6600','--abi=eabi','--define=C665_PLATFORMS','--define=SOC_C6657','--define=C6657','--define=PIL_TARGET_C6655',('--cmd_file='+$config+'/compiler.opt'),'-c',('--output_file='+$obj))
        foreach($include in $includes){$arguments+=('--include_path='+$include)}
        $arguments+='--c99'
        # External references are absolute. Do not force optimization on user code.
        if ($index -lt $sourcePaths.Count -and
            ![IO.Path]::IsPathRooted($sourcePaths[$index]) -and
            $source.Name -notlike '*_algorithm.c' -and
            $sourcePaths[$index] -ne 'board/c6655_board.c') {
            $arguments+='-O2'
        }
        & $compiler @arguments $source.FullName
        if($LASTEXITCODE -ne 0){throw "Compile failed: $($source.FullName)"}
        $objects+=$obj
        $index++
    }
    & $compiler -mv6600 --abi=eabi -z @objects ($config+'/linker.cmd') ('--search_path='+$CompilerRoot+'/lib') --library=libc.a --reread_libs --rom_model ('--output_file='+$OutputDirectory+'/pil.out') ('--map_file='+$OutputDirectory+'/pil.map')
    if($LASTEXITCODE -ne 0){throw 'Link failed'}
    Write-Output "C6655 offline build: $OutputDirectory"
} finally { Set-Location -LiteralPath $oldLocation }
