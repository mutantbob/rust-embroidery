package com.purplefrog.stitchVisualizer;

import java.util.*;

public class UnquoteIterator
    implements Iterator<String>
{
    private final Iterator<String> base;

    public UnquoteIterator(Iterator<String> iterator)
    {
        this.base = iterator;
    }

    @Override
    public boolean hasNext()
    {
        return base.hasNext();
    }

    @Override
    public String next()
    {
        String rval = base.next().trim();

        if (rval.startsWith("\"") && rval.endsWith("\""))
            rval = rval.substring(1, rval.length()-1);
        return rval;
    }
}
