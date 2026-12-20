@echo off
rem Runs NVForever with the schemas shipped beside it (f3forever.exe also finds them itself
rem when double-clicked). With no arguments it opens on the main menu. Game data: asked for at
rem the first start and kept in Documents\My Games\F3Forever\F3Forever.ini; --data "..." or
rem F3FOREVER_DATA overrides it.
rem Examples: f3forever.cmd                         (the main menu)
rem           f3forever.cmd --play --cell Primm     (playing, straight in Primm)
rem           f3forever.cmd --explore               (the free-camera explorer)
set "HERE=%~dp0"
"%HERE%f3forever.exe" --esm-schema "%HERE%schemas\fnv" --nif-schema "%HERE%schemas\nif" %*
