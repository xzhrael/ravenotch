# Render the notch with a software rasterizer

The initial OpenGL build reached 104 MiB of private working set during playback on the development laptop. Use egui with winit, software rasterization and a Win32 bitmap surface to limit graphics driver memory. Repaint on demand and bound animation requests by the selected display's refresh rate. This trades some CPU during transitions for lower steady-state memory.
