package com.purplefrog.stitchVisualizer;

import javafx.collections.*;
import javafx.geometry.*;
import javafx.scene.*;
import javafx.scene.paint.*;
import javafx.scene.shape.*;
import javafx.scene.transform.*;

import java.util.*;

public class StitchCanvas
    extends Group
{

    private static final Color AXIS_COLOR = Color.rgb(128, 255, 128);
    private static final double AXIS_THICKNESS = 0.1;
    private final List<EmbroideryPattern.PerThread> perThread;
    private final int totalStitches;
    private int limit;
    private Translate translate;
    private final Scale scale;
    double strokeThickness = 0.1;
    Group lines;

    private DragState drag;

    public StitchCanvas(EmbroideryPattern embroideryPattern)
    {
        this.totalStitches = sumStitchCount(embroideryPattern.perThread);
        this.perThread = embroideryPattern.perThread;

        lines = new Group();

        double frac = 0.3;
        limit = (int) (frac*totalStitches);

        this.setPickOnBounds(true);

        setOnMousePressed(evt -> {
//            System.out.println("mouse pressed "+evt);
            drag = new DragState(evt.getScreenX(), evt.getScreenY());
        });
        setOnMouseDragged(evt -> {
            updateDrag(evt.getScreenX(), evt.getScreenY());
        });

        Translate translate2;
        {
            StitchCanvas canvas = this;
            BoundingBox bbox = canvas.dataBoundingBox();
            Point2D cxy = StitchCanvas.getCenter(bbox);
            double mag = Math.min(600/bbox.getWidth(), 400/bbox.getHeight());
            mag = mag*0.875;
//            Scale scale = new Scale(mag, -mag, cxy.getX(), cxy.getY());
            this.scale = new Scale(mag, -mag, 0, 0);


            double cx = bbox.getCenterX();
            double cy = bbox.getCenterY();
            translate2 = new Translate(-cx, -cy);
        }

        translate = new Translate(0, 0);
        ObservableList<Transform> transforms = getTransforms();
        transforms.add(translate);
        transforms.add(scale);
        transforms.add(translate2);

        rebuildChildren();
    }

    private void updateDrag(double x, double y)
    {
//        System.out.println(" updateDrag("+x+", "+y+")");
        if (null == drag)
            return;
        double dx = x-drag.startX;
        double dy = y-drag.startY;
        translate.setX(dx+translate.getX());
        translate.setY(dy+translate.getY());
        drag = new DragState(x, y);

    }

    public void rebuildChildren()
    {
        int cursor = this.limit;
        List<Polyline> coordLines = axisPolylines();

        List<Polyline> color = new ArrayList<>();
        List<Polyline> grey = new ArrayList<>();
        for (EmbroideryPattern.PerThread perThread : perThread) {
            if (perThread.coordinates.length <= 0)
                continue;
            Polyline[] parts = polylineFor(perThread, strokeThickness, cursor);
            for (int i = 0; i < parts.length; i++) {
                if (null != parts[i])
                    ((i+1 < parts.length) ? color : grey).add(parts[i]);
            }
            cursor -= perThread.stitchCount();
        }

        ObservableList<Node> children = getChildren();
        children.clear();
        children.addAll(coordLines);
        children.addAll(grey);
        children.addAll(color);
    }

    private List<Polyline> axisPolylines()
    {
        double axisThickness = 1/this.myMagnification();
        double HOOP_WIDTH = 100;
        double HOOP_HEIGHT = 100;
        List<Polyline> coordLines = new ArrayList<>();
        coordLines.add(simpleColoredPolyline(new Double[]{
            -10.0, 0.0,
            HOOP_WIDTH+10.0, 0.0,
        }, AXIS_COLOR, axisThickness));
        coordLines.add(simpleColoredPolyline(new Double[]{
            -10.0, -HOOP_HEIGHT,
            HOOP_WIDTH+10.0, -HOOP_HEIGHT,
        }, AXIS_COLOR, axisThickness));
        coordLines.add(simpleColoredPolyline(new Double[]{
            0.0, 10.0,
            0.0, -(HOOP_HEIGHT+10),
        }, AXIS_COLOR, axisThickness));
        coordLines.add(simpleColoredPolyline(new Double[]{
            HOOP_WIDTH, 10.0,
            HOOP_WIDTH, -(HOOP_HEIGHT+10),
        }, AXIS_COLOR, axisThickness));

        double SPACING = 10;
        for (int v = 0; v*SPACING <= HOOP_HEIGHT; v++) {
            for (int u = 0; u*SPACING <= HOOP_WIDTH; u++) {
                if (u > 0 && u*SPACING < HOOP_WIDTH) {
                    double x = u*SPACING;
                    double y = -v*SPACING;
                    coordLines.add(simpleColoredPolyline(new Double[]{
                        x, y-1,
                        x, y+1,
                    }, AXIS_COLOR, axisThickness));
                }
                if (v > 0 && v*SPACING < HOOP_HEIGHT) {
                    double x = u*SPACING;
                    double y = -v*SPACING;
                    coordLines.add(simpleColoredPolyline(new Double[]{
                        x-1, y,
                        x+1, y,
                    }, AXIS_COLOR, axisThickness));
                }
            }
        }
        return coordLines;
    }

    public static int sumStitchCount(List<EmbroideryPattern.PerThread> perThread)
    {
        return perThread.stream()
            .mapToInt(EmbroideryPattern.PerThread::stitchCount)
            .sum();
    }

    public BoundingBox dataBoundingBox()
    {
        double minx = perThread.parallelStream()
            .map(EmbroideryPattern.PerThread::getMinX)
            .filter(OptionalDouble::isPresent)
            .mapToDouble(OptionalDouble::getAsDouble)
            .min()
            .orElse(0);
        double maxx = perThread.parallelStream()
            .map(EmbroideryPattern.PerThread::getMaxX)
            .filter(OptionalDouble::isPresent)
            .mapToDouble(OptionalDouble::getAsDouble)
            .max()
            .orElse(0);

        double miny = perThread.parallelStream()
            .map(EmbroideryPattern.PerThread::getMinY)
            .filter(OptionalDouble::isPresent)
            .mapToDouble(OptionalDouble::getAsDouble)
            .min()
            .orElse(0);
        double maxy = perThread.parallelStream()
            .map(EmbroideryPattern.PerThread::getMaxY)
            .filter(OptionalDouble::isPresent)
            .mapToDouble(OptionalDouble::getAsDouble)
            .max()
            .orElse(0);

        return new BoundingBox(minx, miny,
            maxx-minx, maxy-miny);
    }

    public Point2D getCenter()
    {
        BoundingBox bbox = dataBoundingBox();

        return getCenter(bbox);
    }

    private double myMagnification()
    {
        return scale.getMxx();
    }

    public void zoomIn()
    {
        double mag = myMagnification();
        mag *= 1.26;
        scale.setX(mag);
        scale.setY(-mag);
        rebuildChildren();
    }

    public void zoomOut()
    {
        double mag = myMagnification();
        mag /= 1.26;
        scale.setX(mag);
        scale.setY(-mag);
        rebuildChildren();
    }

    public void increaseStrokeThickness()
    {
        strokeThickness *= 1.26;
        rebuildChildren();
    }

    public void decreaseStrokeThickness()
    {
        strokeThickness /= 1.26;
        rebuildChildren();
    }

    public double setProgressFrac(double frac)
    {
        this.limit = (int) Math.round(frac*totalStitches);
        rebuildChildren();
        return limit/(double) totalStitches;
    }

    public static Point2D getCenter(BoundingBox bbox)
    {
        return new Point2D((bbox.getMinX()+bbox.getMaxX())/2,
            (bbox.getMinY()+bbox.getMaxY())/2);
    }

    public static Polyline simpleColoredPolyline(Double[] coordinates, Color color, double strokeThickness)
    {
        Polyline testLine = new Polyline();
        testLine.getPoints().addAll(coordinates);
        if (0 == testLine.getPoints().size())
            throw new IllegalStateException();
        testLine.setStrokeWidth(strokeThickness);
        testLine.setStroke(color);
        testLine.setStrokeLineJoin(StrokeLineJoin.ROUND);
        testLine.setStrokeLineCap(StrokeLineCap.ROUND);
        return testLine;
    }

    public static Polyline[] polylineFor(EmbroideryPattern.PerThread perThread, double strokeThickness, int limit)
    {
        Color gray = Color.gray(0.6);
        Color highlight = Color.rgb(255, 0, 0);
        double half = strokeThickness*0.5;
        if (limit <= 0) {
            return new Polyline[]{
                null,
                simpleColoredPolyline(perThread.coordinates, gray, half),
            };
        } else if (perThread.coordinates.length <= 2*limit) {
            return new Polyline[]{
                simpleColoredPolyline(perThread.coordinates, perThread.color, strokeThickness),
                null
            };
        } else {
            int end = Math.min(2*limit, perThread.coordinates.length);
            Double[] alpha = Arrays.copyOfRange(perThread.coordinates, 0, end, Double[].class);
            Double[] dos = Arrays.copyOfRange(perThread.coordinates, end, perThread.coordinates.length, Double[].class);
            Double[] mid = Arrays.copyOfRange(perThread.coordinates, end-2, end+2, Double[].class);
            return new Polyline[]{
                simpleColoredPolyline(alpha, perThread.color, strokeThickness),
                simpleColoredPolyline(mid, highlight, strokeThickness*1.5),
                simpleColoredPolyline(dos, gray, half),
            };

        }
    }

    static class DragState
    {

        public final double startX;
        public final double startY;

        public DragState(double startX, double startY)
        {

            this.startX = startX;
            this.startY = startY;
        }
    }
}
