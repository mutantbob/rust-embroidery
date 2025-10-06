package com.purplefrog.stitchVisualizer;

import javafx.scene.canvas.*;
import javafx.scene.input.*;
import javafx.scene.paint.*;

public class StitchScrubber
    extends Canvas
{
    double frac = 0.3;
    private StitchCanvas stitchCanvas;

    public StitchScrubber(StitchCanvas stitchCanvas)
    {
        this.stitchCanvas = stitchCanvas;
        System.out.println("Stitch scrubber");
//        widthProperty().addListener(e->draw());
//        heightProperty().addListener(e->draw());
        this.setOnMouseClicked(this::handleMouseClick);
        this.setOnMouseDragged(this::handleMouseClick);
    }

    public void handleMouseClick(MouseEvent evt)
    {
        //System.out.println("scrubber click "+evt.getX()+","+evt.getY());

        double x1 = getDootRadius();
        double x2 = getWidth()-x1;
        double newFrac = (evt.getX()-x1)/(x2-x1);
        frac = Math.max(0, Math.min(1, newFrac));
        draw();

        stitchCanvas.setProgressFrac(frac);
    }

    public void draw()
    {
        GraphicsContext g = getGraphicsContext2D();
        double w = getWidth();
        double h = getHeight();
        //System.out.println("draw "+w+" x "+h);

        double r = getDootRadius();

//        test_pattern(g);

        g.clearRect(0, 0, w, h);

        g.setStroke(new Color(0, 0, 0, 1));

        if (true) {
            drawGutter(g, w, r, h/2);
            g.setStroke(new Color(1, 0, 0, 1));
            drawDoot(g, w, h, r, h/2, frac);
/*        g.moveTo(0, h/2);

        g.arc(w/2, h/2, w/2, h/2, 0, )
        g.writePath();
        g.fill();
        g.fillArc();*/
        } else {
            g.strokeOval(0, 0, w, h);
        }
    }

    public double getDootRadius()
    {
        return Math.min(prefHeight(0), getHeight())/2;
    }

    private void drawDoot(GraphicsContext g, double w, double h, double r, double yCenter, double frac)
    {
        double x1 = r;
        double x2 = w-r;

        double x = x1+(x2-x1)*frac;

        g.beginPath();
        g.arc(x, yCenter, r, r, 135, 90);
        g.arc(x, yCenter, r, r, 45, -90);
        g.closePath();
        g.fill();
    }

    public void drawGutter(GraphicsContext g, double w, double r, double yCenter)
    {
        double x2 = w-r;
        g.beginPath();
        //g.moveTo(r,y1-r);
        g.arc(r, yCenter, r, r, 90, 180);
        g.lineTo(x2, yCenter+r);
        g.arc(x2, yCenter, r, r, 270, 180);
        g.closePath();
        g.stroke();
    }


    public void test_pattern(GraphicsContext g)
    {
        g.setStroke(new Color(1, 0, 0, 1));
        g.moveTo(0, 0);
        g.arc(100, 100, 80, 80, 0, 80);
        g.stroke();

        double baseline = 359;
        double x = 200;
        g.setStroke(new Color(0, 1, 0, 1));
        g.moveTo(x, 0);
        g.arc(x+100, 100, 80, 80, 135, baseline);
        g.stroke();

        x = 300;
        g.setStroke(new Color(0, 1, 0, 1));
        g.moveTo(x, 0);
        g.arc(x+100, 100, 40, 40, 135, baseline);
        g.stroke();
    }

    @Override
    public boolean isResizable()
    {
        return true;
    }

    @Override
    public double prefWidth(double v)
    {
        return 400;
    }

    @Override
    public double prefHeight(double v)
    {
        return 30;
    }

    @Override
    public double maxWidth(double v)
    {
        return Double.POSITIVE_INFINITY;
    }

    @Override
    public double maxHeight(double v)
    {
        return Double.POSITIVE_INFINITY;
    }

    @Override
    public double minWidth(double v)
    {
        return 1;
    }

    @Override
    public double minHeight(double v)
    {
        return 1;
    }

    @Override
    public void resize(double w, double h)
    {
        //System.out.println("resize "+w+" x "+h);
        setWidth(w);
        setHeight(h);
        draw();
    }
}
