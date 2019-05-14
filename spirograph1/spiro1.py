from math import *
import spirograph
#import svglib

def normalized(vec):
    d2 = L2(vec)
    return [ x/d2 for x in vec ]


def L2(vec):
    sum = 0
    for x in vec:
        sum += x * x
    d2 = sqrt(sum)
    return d2


def nextSpiroT(spiro, oldT, distance):

    rval = oldT
    x1,y1 = spiro.pos(rval)

    while True:
        x2,y2 = spiro.pos(rval)
        d1 = L2([x2 - x1, y2 - y1])
        if abs(d1 - distance) < distance*0.03:
            #print("d1=%.4f;\tdist=%.4f;\trval=%.4f" % (d1, distance, rval))
            return rval

        dx,dy = spiro.derivative(rval)
        v = L2([dx,dy])
        #print("d1=%.4f;\tv=%.4f;\tdist=%.4f;\trval=%.4f"%(d1, v, distance, rval))
        rval += (distance-d1)/v


def threadCSVLine(*args):

    rval = ",".join([ "\"%s\""%x for x in [*args] ]) + "\n"

    return rval

def mission1(svgFname, csvFname):
    h = w = 100

    svg = """<svg width="%d" height="%d">\n"""%(w,h)

    spiro = spirograph.Spirograph(15, 7, 17, 25)

    svg += """<g transform="translate(%f,%f)">\n"""%(w/2,h/2)

    res = 24*7*5
    thick=1
    d,csv = advancedPath(spiro, thick)

    svg += """<path d="%s" style="stroke:#000; stroke-width:0.1px; fill:none"/>\n"""%(d)

    svg += "</g>\n"
    svg += "</svg>\n"

    with open(svgFname, "w") as f:
        f.write(svg)
        print("wrote "+svgFname)

    with open(csvFname, "w") as f:
        f.write(csv)
        print("wrote %s"%csvFname)

def advancedPath(spiro, thick):

    t=0
    left=True
    d="M"
    csv = """"$","1","0","0","0","Unknown",""\n"""
    csv = threadCSVLine("$", 1, 0,0,0, "Unknown")
    while t<1:
        x,y = spiro.pos(t)
        dx, dy = normalized(spiro.derivative(t))
        if left:
            x1 = x-thick*dy
            y1 = y+thick*dx
        else:
            x1 = x+thick*dy
            y1 = y-thick*dx
        d += " %.3f,%.3f"%(x1,y1)
        csv += threadCSVLine("*","STITCH", x1, y1)

        t = nextSpiroT(spiro, t, 0.2)
        left = not left

    csv +=  threadCSVLine("*", "TRIM", 0,0)
    csv +=  threadCSVLine("*", "END", 0,0)

    return d, csv

def clumsyPath(res, spiro, thick):
    d = "M"
    for i in range(res):
        t = i / res
        x, y = spiro.pos(t)
        dx, dy = normalized(spiro.derivative(t))
        print(dx, dy)

        x1 = x - thick * dy
        y1 = y + thick * dx
        d += " %.3f,%.3f" % (x1, y1)

        x2 = x + thick * dy
        y2 = y - thick * dx
        d += " %.3f,%.3f" % (x2, y2)
    return d


#
#
#


mission1("/tmp/spiro.svg", "/tmp/spiro.csv")