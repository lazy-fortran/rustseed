# The C libraries of cargo: zlib, curl and libgit2, without encryption. This cargo never opens a connection.
# X is the source of rustc, O the folder of the results. The lists and settings are those of the build programs of the packages
Z := $X/vendor/libz-sys/src/zlib
U := $X/vendor/curl-sys
G := $X/vendor/libgit2-sys/libgit2
PART := /let mut cfg = cc::Build::new/,/HAVE_GETSOCKNAME/p;/RECV_TYPE_ARG1/,/SIZEOF_SHORT/p
SOURCES := $(wildcard $Z/*.c) \
	$(addprefix $U/,$(shell sed -n '$(PART)' $U/build.rs | sed -n 's/.*file("\(.*\)").*/\1/p')) \
	$(wildcard $(patsubst %,$G/%/*.c,src src/xdiff src/transports src/streams src/unix deps/pcre deps/http-parser)) \
	$(patsubst %,$G/src/%.c,allocators/failalloc allocators/stdalloc hash/sha1/collisiondetect hash/sha1/sha1dc/sha1 hash/sha1/sha1dc/ubc_check)

$O/libraries.a: $(SOURCES:$X/vendor/%.c=$O/%.o)
	@$(AR) rcsD $@ $^

$O/%.o: $X/vendor/%.c $O/curl.settings $O/include/git2/sys/features.h
	@mkdir -p $(@D)
	$(CC) -O2 -w -fPIC -std=gnu11 -fvisibility=hidden -I$Z $(SETTINGS) -c $< -o $@
$O/libz-sys/%.o: SETTINGS := -DSTDC -D_LARGEFILE64_SOURCE -D_POSIX_SOURCE
$O/curl-sys/%.o: SETTINGS := -I$U/curl/lib -I$U/curl/include @$O/curl.settings
$O/libgit2-sys/%.o: SETTINGS := -I$O/include -I$G/src -I$G/deps/http-parser -I$G/deps/pcre -DGIT_REGEX_BUILTIN=1 -DHAVE_STDINT_H=1 \
	-DHAVE_MEMMOVE=1 -DNO_RECURSE=1 -DNEWLINE=10 -DPOSIX_MALLOC_THRESHOLD=10 -DLINK_SIZE=2 -DPARENS_NEST_LIMIT=250 -DMATCH_LIMIT=10000000 \
	-DMATCH_LIMIT_RECURSION=MATCH_LIMIT -DMAX_NAME_SIZE=32 -DMAX_NAME_COUNT=10000 -DSHA1DC_NO_STANDARD_INCLUDES=1 \
	-DSHA1DC_CUSTOM_INCLUDE_SHA1_C='"common.h"' -DSHA1DC_CUSTOM_INCLUDE_UBC_CHECK_C='"common.h"'

$O/curl.settings:
	@mkdir -p $(@D)
	sed -n '$(PART)' $U/build.rs | sed -nE 's/.*define\("([^"]*)", None\).*/-D\1/p; s/.*define\("([^"]*)", "(.*)"\).*/-D\1="\2"/p' > $@
	echo '-DCURL_DISABLE_FTP -DHAVE_CLOCK_GETTIME_MONOTONIC -DHAVE_GETTIMEOFDAY -DSIZEOF_SSIZE_T=8 -DSIZEOF_SIZE_T=8 -DSIZEOF_LONG=8' >> $@
$O/include/git2/sys/features.h:
	@mkdir -p $O/include
	cp -r $G/include/. $O/include
	printf '#define %s 1\n' GIT_THREADS GIT_USE_NSEC GIT_USE_STAT_MTIM GIT_ARCH_64 GIT_SHA1_COLLISIONDETECT > $@
