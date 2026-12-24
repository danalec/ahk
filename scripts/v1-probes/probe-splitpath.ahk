; The five parts of the SplitPath of the v1.
;
; Measured on the binary of v1.1.37.02 (`script2.cpp`, Line::SplitPath):
; - The extension is what comes after the last dot of the name, and the
;   dot at the start of the name counts: ".bashrc" has the extension
;   "bashrc" and no name without it; "file." has the empty extension and
;   "file"; ".." has the empty extension and ".".
; - The name of a path is what comes after the last backslash, or after
;   the last colon when there is no backslash ("C:Some File.txt" has the
;   name "Some File.txt" and the directory "C:").
; - A URL cuts the directory at the slash and the drive is the scheme and
;   the server: "http://domain.com/dir/file.txt" has the directory
;   "http://domain.com/dir" and the drive "http://domain.com";
;   "file://C:\Folder\File.txt" has the directory "file://C:\Folder" and
;   the drive "file://C:", and a URL with no file has the empty name and
;   the directory and the drive of the server.
; - The whitespace in front of a path is kept in the name and in the
;   directory, and the drive is the letter and the colon after it: the
;   "  C:\x\y.txt" has the directory "  C:\x" and the drive "C:".
; - A share has the server in the drive.
;
; The answer of this probe is `probe-splitpath.txt` next to it.

#Requires AutoHotkey v1.1
bs := Chr(92)
colon := Chr(58)
paths := ["name", ".bashrc", "dir" . bs . ".bashrc", "file.", "dir" . bs . "sub" . bs . "name.ext", "C" . colon . bs . "dir" . bs . "name.txt", "C" . colon . "Some File.txt", "http://domain.com", "http://domain.com/", "http://domain.com/dir/file.txt", "http://domain.com/dir/", "file://C" . colon . bs . "Folder" . bs . "File.txt", "ftp://host/a.b/c", "dir" . bs, "  name.txt", "  C" . colon . bs . "x" . bs . "y.txt", "a.b.c", ".hidden.txt", "..", "C" . colon, bs . bs . "server" . bs . "share" . bs . "file.txt", bs . bs . "server"]
out := ""
for i, path in paths
{
  SplitPath, path, a, b, c, d, e
  out .= "[" path "] a=[" a "] b=[" b "] c=[" c "] d=[" d "] e=[" e "]`n"
}
FileAppend, %out%, %A_ScriptDir%\probe-splitpath.txt
ExitApp
