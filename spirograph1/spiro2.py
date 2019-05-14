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
    #spiro = pointy(17, 7, 45)

    svg += """<g inkscape:groupmode="layer">"""
    svg += """<rect x="-1" y="-1" width="%d" height="%d" style="fill:#fff; stroke:none"/>"""%(w+2,h+2)

    svg += """<g transform="translate(%f,%f)">\n"""%(w/2,h/2)

    thick=1.2
    d,csv, doom , doom2 = advancedPath2(spiro, thick)

    pathPattern = """<path d="%s" style="stroke:%s; stroke-width:0.1px; fill:none; stroke-linejoin: round; stroke-linecap:round"/>\n"""
    svg += pathPattern % (d, "#000")
    svg += pathPattern % (doom, "#f00")
    if len(doom2)>0:
        svg += pathPattern % (doom2, "#00f")

    svg += "</g>\n</g>\n"
    svg += "</svg>\n"

    with open(svgFname, "w") as f:
        f.write(svg)
        print("wrote "+svgFname)

    with open(csvFname, "w") as f:
        f.write(csv)
        print("wrote %s"%csvFname)


def pointy(f1, f2, bigR):
    r1 = f2 * bigR/(f1+f2)
    r2 = f1 * bigR/(f1+f2)
    return spirograph.Spirograph(f1, f2, r1, r2)


def correctPolarity(t1, t2):
    delta = t1-t2
    if delta<0:
        delta += 1
    return delta<0.5


def advancedPath(spiro, thick):

    dt=0
    t= 0* 0.041
    left=True
    d="M"
    doom=""
    doom2=""
    csv = threadCSVLine("$", 1, 0,0,0, "Unknown")
    while t<0.085:
        x,y = spiro.pos(t)
        dx, dy = normalized(spiro.derivative(t))
        if left:
            x1 = x-thick*dy
            y1 = y+thick*dx
        else:
            x1 = x+thick*dy
            y1 = y-thick*dx

        if "0.0792" == "%.4f"%t:
            print("debug %f"%t)
        t2, d2 = spiro.closestOtherPoint(t,x1,y1)
        if t2 is None:
            safe=True
        else:
            x2,y2 = spiro.pos(t2)
            if "54.509,71.641" == "%.3f,%.3f"%(x2,100-y2):
                print(t, t2)
            safe = L2( [x2-x1, y2-y1]) > thick
            safe = safe or correctPolarity(t, t2)
            if safe:
                doom2 += "M %f,%f %f,%f" % (x1, y1, x2, y2)

        if safe:
            d += " %.3f,%.3f"%(x1,y1)
            csv_line = threadCSVLine("*", "STITCH", x1, y1)
            csv += csv_line
            print(t, csv_line, end="")
        else:
            doom += "M %f,%f %f,%f"%(x1,y1, x2,y2)

        t = nextSpiroT(spiro, t, 0.2)
        left = not left

    csv +=  threadCSVLine("*", "TRIM", 0,0)
    csv +=  threadCSVLine("*", "END", 0,0)

    return d, csv, doom, doom2


class EmbroideryStroker:
    def __init__(self, path, thick):
        self.path = path
        self.thick = thick

        self.calc()

    def calc(self, advance = 0.3):
        self.csv=""
        self.d="M"
        self.doom=""
        self.doom2=""

        t=0.0001
        t=0.100

        left=True
        self.trim=False

        while t<0.140: #  should be 1
            self.calculateFor(t, left)

            t = nextSpiroT(self.path, t, advance)
            left = not left

        self.addCSV("*", "TRIM", 0,0)
        self.addCSV("*", "END", 0,0)


    def addCSV(self, *args):
        line = threadCSVLine(*args)
        self.csv += line
        print(line, end="")


    def calculateFor(self,t, left):

        x, y = self.path.pos(t)
        dx, dy = normalized(self.path.derivative(t))

        thick2 = self.thick*2
        # rotate 90 degrees
        dx2 = self.thick * dy
        dy2 = -self.thick * dx
        if left:
            dx2 = -dx2
            dy2 = -dy2

        x1 = x + dx2
        y1 = y + dy2
        safe, x1,y1, t2 = self.pickPointOutsideCurve(t, x1,y1, -2*dx2, -2*dy2, self.thick*1.05)

        x2,y2 = self.path.pos(t2)

        if safe:
            if self.trim:
                self.d+= " M"
                verb = "TRIM"
                self.trim= False
            else:
                verb = "STITCH"
            self.d += " %.3f,%.3f" % (x1, y1)
            self.addCSV("*", verb, x1, y1)
        else:
            self.trim=True
            self.doom += " M %f,%f %f,%f" % (x1, y1, x2, y2)

    def pickPointOutsideCurve(self, t0, x0,y0, dx, dy, thick):

        t2, d2 = self.path.closestOtherPoint(t0, x0,y0)
        if t2 is None or d2>thick or correctPolarity(t0, t2):
            safe=True
            return safe, x0,y0, t2

        q1=0
        q9=1
        epsilon = 0.01
        while True:
            nhood = spirograph.SpirographNeighborhood(self.path, t2)
            while q9-q1 > epsilon:
                q5 = (q9+q1)/2

                x5 = x0 + q5*dx
                y5 = y0 + q5*dy

                t2,d2 = nhood.closestOtherPoint(t0, x5,y5)
                #print("PPOC\tq[%.3f,%.3f]\t%.3f,%.3f\t%.4f\t%.4f"%(q1, q9, x5,y5, t2, d2))
                if t2 is None:
                    raise BaseException("not sure how this happened")

                if d2 > thick:
                    q9=q5
                else:
                    q1=q5
            safe = q9 + epsilon < 1
            x5 = x0+q9*dx
            y5 = y0+q9*dy
            if not safe:
                break

            print("cleared segment at %f, "%t2, end="")
            t2,d2 = self.path.closestOtherPoint(t0, x5,y5)
            print("comparing to %f, %f"%(t2,d2))
            if t2 is None or d2>thick or correctPolarity(t0, t2):
                break

            # make another pass to check against this other overlapping segment
            q9=1

        #if not safe:
        #    print(safe, x5, y5, t2)
        return safe, x5, y5, t2


def advancedPath2(spiro, thick):

    stitcher = EmbroideryStroker(spiro, thick)

    return stitcher.d, stitcher.csv, stitcher.doom, stitcher.doom2


#
#
#

mission1("/tmp/spiro.svg", "/tmp/spiro.csv")