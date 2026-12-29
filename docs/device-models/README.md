# Device pictures

The pictures in `src-tauri/src/devices` are 3D models of our own, written as shapes in `models.py`
(no logos, no photos of the makers). To make them again, with Blender 5.3 and Python with Pillow:

    blender -b -P go.py -- <folder> 640 [names]
    python small.py <folder> ../../src-tauri/src/devices

`dualsense.png` comes from a 3D model made with [Meshy AI](https://www.meshy.ai), put in the same light with
`mesh.py` (a plain button covers the maker's mark). Any FBX or GLB works:

    COVER=0,.24,.46 blender -b -P mesh.py -- <model.fbx> <folder>/dualsense.png 640 0 -10 0 0

`spacebuds.png` and `case_round.png` are Meshy models too (`TINT` colours the white earbuds and their tips, `PLAIN` smooths the raised letters off the lid):

    TINT=2b2d31,17181b blender -b -P mesh.py -- <earbuds.fbx> <folder>/spacebuds.png 640 0 0 0 0
    PLAIN=0,-.49,.25 blender -b -P mesh.py -- <case.fbx> <folder>/case_round.png 640 0 45 0 330

So is `boompop_pro.png` (`PAINT` paints over letters printed on the outer sides):

    PAINT=.72,-.25,.24 blender -b -P mesh.py -- <headphones.fbx> <folder>/boompop_pro.png 640 0 0 0 325
