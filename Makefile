
LEC=$(HOME)/vendor/Embroidermodder/libembroidery-convert

all: /tmp/penrose.pes /tmp/spiro.pes

%.pes: %.csv
	$(LEC)/libembroidery-convert $< $@


/tmp/penrose.csv:
	sh $(HOME)/src/coral-3d/penrose/target/appassembler/bin/embroideryPenrose
