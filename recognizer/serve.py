"""Passes pictures to the recognizer and its results back, for SIERO's screenshot import.

Reads from standard input, one request at a time: a line of JSON, then `size` bytes for a picture.

    {"op": "read", "size": 12345}                 the result of analyse(), or an error
    {"op": "fields", "raw": {...}, "item": "..."}   stars and levels of a cell, checked for an item

Answers with one line of JSON on standard output and ends when the input ends. It writes no files.
The recognizer itself is used as it was frozen; nothing here decides anything about an item.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
os.environ["OPENCV_IO_MAX_IMAGE_PIXELS"] = str(40_000_000)
sys.path.insert(0, os.path.join(HERE, "root", "pipeline", "out", "recognizer", "candidate"))
sys.dont_write_bytecode = True

# Only answers may reach standard output, whatever a library prints.
answers = sys.stdout.buffer
sys.stdout = sys.stderr

import cv2  # noqa: E402
import numpy as np  # noqa: E402
from run import Recognizer  # noqa: E402


def read(recognizer, data):
    try:
        picture = cv2.imdecode(np.frombuffer(data, np.uint8), cv2.IMREAD_COLOR) if data else None
    except cv2.error:
        return {"error": "too_large"}
    if picture is None:
        return {"error": "not_a_picture"}
    return recognizer.analyse(picture, "auto")


def main():
    recognizer = Recognizer()
    requests = sys.stdin.buffer
    while line := requests.readline():
        try:
            request = json.loads(line)
            if request["op"] == "read":
                answer = read(recognizer, requests.read(request["size"]))
            else:
                fields, _ = recognizer.progression(request["raw"], request["item"])
                answer = {"fields": fields}
        except Exception as e:  # one bad picture must not end the import
            print(f"{type(e).__name__}: {e}", file=sys.stderr)
            answer = {"error": "failed"}
        text = json.dumps(answer, ensure_ascii=False, default=lambda v: v.item())
        answers.write(text.encode() + b"\n")
        answers.flush()


if __name__ == "__main__":
    main()
