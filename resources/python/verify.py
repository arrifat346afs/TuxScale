"""Check worker imports without requiring an NVIDIA GPU to use NCNN."""
import json

import cv2
import numpy
import packaging
import spandrel
import torch
import torchvision
from PIL import Image, ImageOps

print("PyTorch", torch.__version__, "CUDA:", torch.cuda.is_available())
# Later launches can check these files without importing PyTorch.
modules = (cv2, numpy, packaging, spandrel, torch, torchvision, Image, ImageOps)
print("TuxScale ready:" + json.dumps([module.__file__ for module in modules]))
