# Compiles in the present folder the C files that R3 wrote. GCC needs up to 5 GB of memory for the largest ones
program: $(patsubst %.c,%.o,$(filter %.c,$(shell tar -tf ../out.tar))) $(OBJECTS)
	$(CC) $^ $(LIBRARIES) -o $@ -lpthread -ldl -lm -lgcc_eh 2> ../link.log || { cat ../link.log; exit 1; }
%.o: %.c
	$(CC) -O2 -w -fno-strict-aliasing -fno-builtin -c $<
