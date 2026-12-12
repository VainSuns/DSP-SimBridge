param(
    [Parameter(Mandatory=$true)][string]$SdkRoot,
    [Parameter(Mandatory=$true)][string]$CompilerRoot,
    [Parameter(Mandatory=$true)][string]$ProjectRoot,
    [string]$XdcRoot,
    [string]$OutputDirectory,
    [string[]]$AdditionalSources=@(),
    [string[]]$IncludeDirectories=@()
)
# Offline compiler only. This script never connects to a target or downloads code.
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'patch-ti-driver.ps1')
$ProjectRoot=(Resolve-Path -LiteralPath $ProjectRoot).Path
if (!$XdcRoot) { $XdcRoot=Join-Path $SdkRoot 'xdctools_3_23_04_60' }
if (!$OutputDirectory) { $OutputDirectory=Join-Path $ProjectRoot 'build-c6655' }
$ndk=Join-Path $SdkRoot 'ndk_2_21_02_43/packages'
$pdk=Join-Path $SdkRoot 'pdk_C6657_1_1_2_6/packages'
$bios=Join-Path $SdkRoot 'bios_6_33_06_50/packages'
$compiler=Join-Path $CompilerRoot 'bin/cl6x.exe'
$xs=Join-Path $XdcRoot 'xs.exe'
foreach($required in @($ndk,$pdk,$bios,$compiler,$xs)) {
    if(!(Test-Path -LiteralPath $required)){ throw "Missing TI dependency: $required" }
}
New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
$OutputDirectory=(Resolve-Path -LiteralPath $OutputDirectory).Path
$config=Join-Path $OutputDirectory 'configPkg'
$cfg=Join-Path $PSScriptRoot 'c6655.cfg'
$oldLocation=Get-Location
try {
    Set-Location -LiteralPath $OutputDirectory
    & $xs "--xdcpath=$bios;$ndk;$pdk" xdc.tools.configuro -o $config -t ti.targets.elf.C66 -p ti.platforms.evm6657 -r release -c $CompilerRoot $cfg
    if($LASTEXITCODE -ne 0){throw 'XDC configuration failed'}
    $includes=@($ProjectRoot,$ndk,$pdk,$bios,(Join-Path $XdcRoot 'packages'))
    # Project C sources include copied Core, generated adapters, and target files.
    $manifest=Join-Path $ProjectRoot 'sources.json'
    if(Test-Path -LiteralPath $manifest) {
        $sourcePaths=@(Get-Content -Raw -LiteralPath $manifest | ConvertFrom-Json)
        $sources=@($sourcePaths | ForEach-Object {
            $path=if([IO.Path]::IsPathRooted($_)){$_}else{Join-Path $ProjectRoot $_}
            Get-Item -LiteralPath $path
        })
    } else {
        throw "Missing source manifest: $manifest"
    }
    if(!$sources.Count){throw 'No generated C sources found'}
    $sources+=@($AdditionalSources | ForEach-Object { Get-Item -LiteralPath $_ })
    $driverSources=@(Get-C6655DriverSources $pdk (Join-Path $OutputDirectory 'ti-driver'))
    $driverIncludes=@('ti/drv/emac','ti/drv/emac/src','ti/csl','ti/transport/ndk/nimu') |
        ForEach-Object { Join-Path $pdk $_ }
    $includes+=@($sources | ForEach-Object { $_.DirectoryName } | Select-Object -Unique)
    $includes+=$IncludeDirectories
    $objects=@()
    $index=0
    foreach($source in ($sources+$driverSources)) {
        $isDriver=$driverSources -contains $source
        $objectName=if($isDriver){"ti_$($source.BaseName).obj"}else{"source_$index.obj"}
        $obj=Join-Path $OutputDirectory $objectName
        $arguments=@('-mv6600','--abi=eabi','--define=C665_PLATFORMS','--define=SOC_C6657','--define=C6657','--define=PIL_TARGET_C6655',('--cmd_file='+$config+'/compiler.opt'),'-c',('--output_file='+$obj))
        foreach($include in $includes){$arguments+=('--include_path='+$include)}
        if($isDriver) {
            $arguments+=@('-O2','--define=_INCLUDE_NIMU_CODE','--define=MAKEFILE_BUILD','--define=EMAC_DEBUG')
            foreach($include in $driverIncludes){$arguments+=('--include_path='+$include)}
        } else {
            $arguments+='--c99'
            # External references are absolute. Added sources and user algorithms
            # keep their original compiler and floating-point settings.
            if ($index -lt $sourcePaths.Count -and
                ![IO.Path]::IsPathRooted($sourcePaths[$index]) -and
                $source.Name -notlike '*_algorithm.c') {
                $arguments+='-O2'
            }
        }
        & $compiler @arguments $source.FullName
        if($LASTEXITCODE -ne 0){throw "Compile failed: $($source.FullName)"}
        $objects+=$obj
        $index++
    }
    & $compiler -mv6600 --abi=eabi -z @objects ($config+'/linker.cmd') ('--search_path='+$CompilerRoot+'/lib') --library=libc.a --reread_libs --rom_model ('--output_file='+$OutputDirectory+'/pil.out') ('--map_file='+$OutputDirectory+'/pil.map')
    if($LASTEXITCODE -ne 0){throw 'Link failed'}
} finally { Set-Location -LiteralPath $oldLocation }
