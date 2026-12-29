$ErrorActionPreference = 'Stop'
$qpv = 'C:\Users\danalec\Documents\src\Quick-Picto-Viewer'
$run = 'C:\Users\danalec\Documents\src\ahk\target\tmp\qpv-run'

New-Item -ItemType Directory -Force -Path $run | Out-Null

# the script of QPV
Copy-Item "$qpv\quick-picto-viewer.ahk" "$run\quick-picto-viewer.ahk" -Force
Copy-Item "$qpv\quick-picto-viewer.ini" "$run\quick-picto-viewer.ini" -Force
Copy-Item "$qpv\quick-picto-viewer-recents.ini" "$run\quick-picto-viewer-recents.ini" -Force

# the libraries of the script and the resources
Copy-Item "$qpv\lib" "$run\lib" -Recurse -Force
Copy-Item "$qpv\resources" "$run\resources" -Recurse -Force

# the DLLs of the machine: hard links, so that the copy costs no space
foreach ($name in @(
    'FreeImage.dll', 'msvcr100.dll', 'opencv_world4140.dll', 'pdfium.dll',
    'qpvmain.dll', 'sqlite3.dll', 'ucrtbase.dll', 'vcomp140.dll',
    'vcruntime140.dll', 'vcruntime140_1.dll', 'SetUserFTA.exe', 'exiftool.exe',
    'qpv-icon.ico')) {
    $source = Join-Path $qpv $name
    if (Test-Path $source) {
        $target = Join-Path $run $name
        if (Test-Path $target) { continue }
        New-Item -ItemType HardLink -Path $target -Target $source | Out-Null
    }
}

# a recents file with two entries, so that the menu of the recent files has
# something to show
$recents = Join-Path $run 'quick-picto-viewer-recents.ini'
@"
[RecentImgOpened]
E1=C:\Users\danalec\Documents\src\Quick-Picto-Viewer\resources\brush-texture-6.png
E2=C:\Users\danalec\Documents\src\Quick-Picto-Viewer\resources\brush-texture-1.png
[RecentFolderOpened]
E1=C:\Users\danalec\Documents\src\Quick-Picto-Viewer\resources
"@ | Set-Content -Path $recents -Encoding utf8NoBOM

Write-Output "the run directory: $run"
Get-ChildItem $run | Select-Object Mode, Length, Name | Format-Table -AutoSize
