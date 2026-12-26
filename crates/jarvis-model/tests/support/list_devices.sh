#!/bin/sh
# Stands for `llama-server --verbose --list-devices`: prints what it was
# given, and refuses other arguments as llama-server refuses a wrong one.
[ "$*" = "--verbose --list-devices" ] || exit 1
echo "Available devices:"
echo "order: $CUDA_DEVICE_ORDER" >&2
