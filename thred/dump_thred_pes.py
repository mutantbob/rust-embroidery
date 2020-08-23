#!/usr/bin/python

#https://github.com/frno7/libpes/wiki/PES-format

import struct
import io


class SVGDumper:
    def __init__(self, fname, w, h):

        self.f = open(fname, "w")
        self.f.write("""<svg width="%r" height="%r" version="1.1">\n"""%(w,h))

        self.pos = (0,0)
        self.d = "M "
        self.stitchBuffer=0

    def close(self):
        self.f.write("</svg>\n")
        self.f.close()

    def move(self, dx, dy):
        self.pos = (self.pos[0]+dx, self.pos[1]+dy)
        self.d += " %r,%r"%self.pos

        self.stitchBuffer += 1

    def jump(self):
        if self.stitchBuffer>1:
            self.f.write("""<path d="%s" style="stroke:#800; fill:none"/>\n"""%(self.d))
        self.d = "M"
        self.stitchBuffer = 0

    def trim(self):
        self.jump()

    def stop(self):
        self.jump()

#
#


def getShort(f, count=1):
    rval = struct.unpack("<"+"h"*count, f.read(2*count))
    if count==1:
        return rval[0]
    else:
        return rval


def getUShort(f, count=1):
    rval = struct.unpack("<" + "H" * count, f.read(2 * count))
    if count == 1:
        return rval[0]
    else:
        return rval


def getSChar(f, count=1):
    rval = struct.unpack("<" + "b" * count, f.read(count))
    if count == 1:
        return rval[0]
    else:
        return rval


def getUChar(f, count=1):
    rval = struct.unpack("<" + "B" * count, f.read(count))
    if count == 1:
        return rval[0]
    else:
        return rval


def getFloat32(f, count=1):
    return struct.unpack('f'*count, f.read(4*count))

def read2String(f):
    len = getShort(f)
    return f.read(len)


def parsePECStitchDx(f):
    """

    :param f:
    :return: dx, trim, jump, stop, end
    """
    c1 = getUChar(f)
    if c1 == 0xff:
        return 0, False, False, False, True
    if c1 == 0xfe:
        return 0, False, False, True, False

    if 0 == (c1&0x80):
        if c1&0x40:
            c1 = c1-0x80
        return c1, False, False, False, False
    else:
        trim = 0 != (c1&0x40)
        jump = 0 != (c1&0x20)
        dx = ((c1&0xf)<<8) |getUChar(f)
        if dx>=0x800:
            dx = dx-0x1000
        return dx, trim, jump, False, False


def dumpCSewSeg_header(f):

    ltrb = [ getShort(f) for i in range(8)]
    print("left/top/right/bottom x2 :\t%r"%ltrb)

    affine = getFloat32(f, 6)
    print("affine :\t%r"% ( affine, ))

    print("??:\t%d"%getShort(f))
    print("x transform?:\t%d"%getShort(f))
    print("y transform?:\t%d"%getShort(f))
    print("width:\t%d"%getShort(f))
    print("height:\t%d"%getShort(f))
    print("??:\t%r"%f.read(8))
    print("block count:\t%d"%getShort(f))


def dumpCSewSeg_stitchList(f):
    print("stitch type:\t%d"%getShort(f))
    print("thread index:\t%d"%getShort(f))
    coordinateCount = getShort(f)
    print("coordinate count:\t%d" % coordinateCount)
    xys = getShort(f, 2*coordinateCount)
    print("coordinates:\t%r"%( xys, ))

def dumpCSewSeg_colorList(f):
    colorCount = getUShort(f)
    print("color count:\t%d" % colorCount)
    print("colors :\t%r"%( getUShort(f, colorCount *2), ) )

def dumpCSewSeg_segmentBlock(f):
    while True:
        dumpCSewSeg_stitchList(f)
        ccode = getUShort(f)
        print("continuation code:\t%x"%ccode)
        if 0x8003 != ccode:
            break
    f.seek(-2, io.SEEK_CUR)
    if False:
        print(f.read(16))
        raise BaseException("debug")
    dumpCSewSeg_colorList(f)

    print("file pointer ", f.tell())

def dumpBlock(f):
    blockCode = read2String(f)
    print(blockCode)

    if b'CEmbOne' == blockCode:
        dumpCSewSeg_header(f)
    elif b'CSewSeg' == blockCode:
        while dumpCSewSeg_segmentBlock(f):
            dumpCSewSeg_header(f)
    else:
        raise BaseException("I do not know how to dump a %r"%blockCode)

def dumpPES1(f):
    pecOffset = int.from_bytes(f.read(4), 'little')
    print("PEC offset:\t%d" % pecOffset)

    hoopSizeCode = getShort(f)
    print("hoop size code:\t%d"%hoopSizeCode)

    useExistingDesignArea = getShort(f)
    print("use existing design area:\t%d"%useExistingDesignArea)

    blockCount = getShort(f)
    print("CSewSeg block count :\t%d" % blockCount)

    while True:
        ccode1 = getUShort(f)
        ccode2 = getUShort(f)
        print("continuation code %x %x"%(ccode1, ccode2))
        if ccode1 == 0xffff and ccode2==0:
            dumpBlock(f)
        elif ccode1==0 and ccode2==0:
            break
        else:
            raise BaseException("weird ccode %x %x"%(ccode1, ccode2))
        print()


def dumpPEC(f):
    label = f.read(19)
    print("label:\t%r"%label)
    print("unknown:\t%r" %f.read(1+11+1+2))

    print("thumbnail width:\t8x%d"%getUChar(f))
    print("thumbnail height:\t%d"%getUChar(f))
    print("unknown:\t%r" %f.read(12))
    nColors = 1+getSChar(f)
    print("number of colors:\t %d" % (nColors))
    print("palette index:\t%r"%( getUChar(f, nColors), ))
    print("unknown:\t%r" %f.read(463-nColors))

    print("unknown:\t%d"%getUShort(f))
    print("offset to thumbnail:\t%d"%getUShort(f))
    print("unknown:\t%x"%getUShort(f))
    print("unknown:\t%x"%getUShort(f))
    width = getUShort(f)
    height = getUShort(f)
    print("width x height:\t%d x %d" % (width, height))
    print("unknown:\t%x"%getUShort(f))
    print("unknown:\t%x"%getUShort(f))
    print("unknown:\t%r"%f.read(4))

    svg = SVGDumper("/tmp/x.svg", width, height)

    while True:
        dx, trim, jump, stop, end = parsePECStitchDx(f)
        if end:
            print("\nend %d"%dx)
            break
        if stop:
            print("\nstop %r"%( getUChar(f, 2), ))
            svg.stop()
            continue
        dy, trim2, jump2, stop, end = parsePECStitchDx(f)
        prefix=""
        if trim or trim2:
            prefix += "trim "
            svg.trim()
        if jump or jump2:
            prefix += "jump "
            svg.jump()
        if prefix != "":
            prefix = "\n"+prefix
        print("%s%d,%d "%(prefix, dx, dy), end="")
        svg.move(dx, dy)

    print()
    svg.close()

def mission1(infname):
    with open(infname, "rb") as f:
        magic = f.read(8)
        print(magic)

        if magic == b'#PES0001':
            dumpPES1(f)
        else:
            raise  BaseException("I do not know how to parse a %r"%magic)

        dumpPEC(f)
        print("more:\t%r"%f.read(16))

#mission1("/home/thoth/src/embroidery/floral_valentine_heart/nle18heart44pm.pes")
#mission1("/tmp/x.pes")
mission1("/tmp/ken.pes")
#mission1("/auto/usb/dai-kenja/ken.pes")
