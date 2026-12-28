# Device pictures

The pictures in `src-tauri/src/devices` are 3D models of our own, written as shapes in `models.py`
(no logos, no photos of the makers). To make them again, with Blender 5.3 and Python with Pillow:

    blender -b -P go.py -- <folder> 640 [names]
    python small.py <folder> ../../src-tauri/src/devices

`dualsense.png` comes from a 3D model made with [Meshy AI](https://www.meshy.ai), put in the same light with
`mesh.py` (a plain button covers the maker's mark). Any FBX or GLB works:

    COVER=0,.24,.46 blender -b -P mesh.py -- <model.fbx> <folder>/dualsense.png 640 0 -10 0 0
