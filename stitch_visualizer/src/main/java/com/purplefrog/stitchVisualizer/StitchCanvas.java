package com.purplefrog.stitchVisualizer;

import javafx.geometry.*;
import javafx.scene.*;
import javafx.scene.paint.*;
import javafx.scene.shape.*;
import javafx.scene.transform.*;

import java.util.*;

public class StitchCanvas
    extends Group
{

    private final List<EmbroideryPattern.PerThread> perThread;
    private final int totalStitches;
    private final Translate translate;
    double strokeThickness = 0.1;

    List<Polyline> polylines = new ArrayList<>();


    private DragState drag;

    public StitchCanvas(EmbroideryPattern embroideryPattern)
    {
        this.totalStitches = sumStitchCount(embroideryPattern.perThread);
        this.perThread = embroideryPattern.perThread;
        double frac = 0.3;
        rebuildChildren((int)(frac * totalStitches));

        setOnMousePressed(evt->{
            System.out.println("mouse pressed "+evt);
            drag = new DragState(evt.getX(), evt.getY());
        });
        setOnMouseDragged(evt->{
            updateDrag(evt.getX(), evt.getY());
        });

        translate = new Translate(0, 0);
        getTransforms().add(translate);
    }

    private void updateDrag(double x, double y)
    {
        System.out.println(" updateDrag("+x+", "+y+")");
        if (null == drag)
            return;
        double dx = x-drag.startX;
        double dy = y - drag.startY;
        translate.setX( dx + translate.getX());
        translate.setY( dy + translate.getY());
        drag = new DragState(x,y);

    }

    public void rebuildChildren(int limit)
    {
        List<Polyline> color = new ArrayList<>();
        List<Polyline> grey = new ArrayList<>();
        for (EmbroideryPattern.PerThread perThread : perThread) {
            if (perThread.coordinates.length<=0)
                continue;
            Polyline[] parts = polylineFor(perThread, strokeThickness, limit);
            for (int i=0; i<parts.length; i++) {
                if (null != parts[i])
                    ((i + 1 < parts.length) ? color : grey).add(parts[i]);
            }
            limit -= perThread.stitchCount();
        }

        getChildren().clear();
        getChildren().addAll(grey);
        getChildren().addAll(color);
    }

    public static int sumStitchCount(List<EmbroideryPattern.PerThread> perThread)
    {
        return perThread.stream()
            .mapToInt(EmbroideryPattern.PerThread::stitchCount)
            .sum();
    }

    public BoundingBox dataBoundingBox()
    {
        double minx =perThread.parallelStream()
            .map(EmbroideryPattern.PerThread::getMinX)
            .filter(OptionalDouble::isPresent)
            .mapToDouble(OptionalDouble::getAsDouble)
            .min()
             .orElse(0);
        double maxx =perThread.parallelStream()
            .map(EmbroideryPattern.PerThread::getMaxX)
            .filter(OptionalDouble::isPresent)
            .mapToDouble(OptionalDouble::getAsDouble)
            .max()
            .orElse(0);

        double miny =perThread.parallelStream()
            .map(EmbroideryPattern.PerThread::getMinY)
            .filter(OptionalDouble::isPresent)
            .mapToDouble(OptionalDouble::getAsDouble)
            .min()
            .orElse(0);
        double maxy =perThread.parallelStream()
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

    public void increaseStrokeThickness()
    {
        strokeThickness *= 1.26;
        for (Polyline pl1 : polylines) {
            pl1.setStrokeWidth(strokeThickness);
        }
    }

    public void decreaseStrokeThickness()
    {
        strokeThickness /= 1.26;
        for (Polyline pl1 : polylines) {
            pl1.setStrokeWidth(strokeThickness);
        }
    }

    public double setProgressFrac(double frac)
    {
        int limit = (int) Math.round(frac * totalStitches);
        rebuildChildren(limit);
        return limit / (double)totalStitches;
    }

    public static Point2D getCenter(BoundingBox bbox)
    {
        return new Point2D((bbox.getMinX() + bbox.getMaxX()) / 2,
            (bbox.getMinY() + bbox.getMaxY()) / 2);
    }

    public static Polyline simpleColoredPolyline(Double[] coordinates, Color color, double strokeThickness)
    {
        Polyline testLine = new Polyline();
        testLine.getPoints().addAll(coordinates);
        if (0==testLine.getPoints().size())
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
        Color highlight = Color.rgb(255, 0,0);
        double half = strokeThickness*0.5;
        if (limit <=0) {
            return new Polyline[] {
                null,
                simpleColoredPolyline(perThread.coordinates, gray, half),
            };
        } else if (perThread.coordinates.length <= 2*limit) {
            return new Polyline[] {
                simpleColoredPolyline(perThread.coordinates, perThread.color, strokeThickness),
                null
            };
        } else {
            int end = Math.min( 2 * limit, perThread.coordinates.length);
            Double[] alpha = Arrays.copyOfRange(perThread.coordinates, 0, end, Double[].class);
            Double[] dos = Arrays.copyOfRange(perThread.coordinates, end, perThread.coordinates.length, Double[].class);
            Double[] mid = Arrays.copyOfRange(perThread.coordinates, end-2, end+2, Double[].class);
            return new Polyline[] {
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
