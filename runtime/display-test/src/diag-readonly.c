/* SPDX-License-Identifier: GPL-3.0-or-later
 * Copyright (C) 2026 HelloGuyWhoSeesThis
 */
// Read-only DRM diagnostic. Does not create buffers, change CRTCs, flip pages,
// set properties, take/release DRM master, reboot, or flash anything.

#include <drm/drm.h>
#include <drm/drm_mode.h>

#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <unistd.h>

#define DEVICE "/dev/dri/card0"

static const char *errno_name(int err) {
    switch (err) {
        case 0: return "SUCCESS";
        case ENOTTY: return "ENOTTY";
        case EINVAL: return "EINVAL";
        case EFAULT: return "EFAULT";
        case EACCES: return "EACCES";
        case EPERM: return "EPERM";
        case EBADF: return "EBADF";
        case ENODEV: return "ENODEV";
        case EAGAIN: return "EAGAIN";
        case ENOMEM: return "ENOMEM";
        case EBUSY: return "EBUSY";
        case ENOSPC: return "ENOSPC";
#ifdef EOPNOTSUPP
        case EOPNOTSUPP: return "EOPNOTSUPP";
#endif
        default: return "OTHER";
    }
}

static int probe(int fd, unsigned long request, void *arg, const char *name, const char *detail) {
    errno = 0;
    int rc = ioctl(fd, request, arg);
    int err = errno;
    if (rc == 0) {
        printf("%-38s ret=0 errno=0 (SUCCESS)%s%s\n", name, detail ? " " : "", detail ? detail : "");
    } else {
        printf("%-38s ret=%d errno=%d (%s: %s; name=%s)%s%s\n",
               name, rc, err, errno_name(err), strerror(err), errno_name(err), detail ? " " : "", detail ? detail : "");
        /* Keep errno printed numerically and symbolically; don't collapse to ENOTTY. */
    }
    return rc;
}

static void *xcalloc(size_t count, size_t size) {
    void *p = calloc(count ? count : 1, size ? size : 1);
    if (!p) {
        perror("calloc");
        exit(2);
    }
    return p;
}

static const char *connector_type_name(uint32_t type) {
    switch (type) {
        case DRM_MODE_CONNECTOR_Unknown: return "Unknown";
        case DRM_MODE_CONNECTOR_VGA: return "VGA";
        case DRM_MODE_CONNECTOR_DVII: return "DVI-I";
        case DRM_MODE_CONNECTOR_DVID: return "DVI-D";
        case DRM_MODE_CONNECTOR_DVIA: return "DVI-A";
        case DRM_MODE_CONNECTOR_Composite: return "Composite";
        case DRM_MODE_CONNECTOR_SVIDEO: return "S-Video";
        case DRM_MODE_CONNECTOR_LVDS: return "LVDS";
        case DRM_MODE_CONNECTOR_Component: return "Component";
        case DRM_MODE_CONNECTOR_9PinDIN: return "9-pin DIN";
        case DRM_MODE_CONNECTOR_DisplayPort: return "DisplayPort";
        case DRM_MODE_CONNECTOR_HDMIA: return "HDMI-A";
        case DRM_MODE_CONNECTOR_HDMIB: return "HDMI-B";
        case DRM_MODE_CONNECTOR_TV: return "TV";
        case DRM_MODE_CONNECTOR_eDP: return "eDP";
        case DRM_MODE_CONNECTOR_VIRTUAL: return "Virtual";
        case DRM_MODE_CONNECTOR_DSI: return "DSI";
        case DRM_MODE_CONNECTOR_DPI: return "DPI";
        case DRM_MODE_CONNECTOR_WRITEBACK: return "Writeback";
        case DRM_MODE_CONNECTOR_SPI: return "SPI";
        case DRM_MODE_CONNECTOR_USB: return "USB";
        default: return "Other";
    }
}

static const char *connection_name(uint32_t connection) {
    switch (connection) {
        case 1: return "connected";
        case 2: return "disconnected";
        case 3: return "unknown";
        default: return "other";
    }
}

static const char *encoder_type_name(uint32_t type) {
    switch (type) {
        case DRM_MODE_ENCODER_NONE: return "none";
        case DRM_MODE_ENCODER_DAC: return "DAC";
        case DRM_MODE_ENCODER_TMDS: return "TMDS";
        case DRM_MODE_ENCODER_LVDS: return "LVDS";
        case DRM_MODE_ENCODER_TVDAC: return "TVDAC";
        case DRM_MODE_ENCODER_VIRTUAL: return "virtual";
        case DRM_MODE_ENCODER_DSI: return "DSI";
        case DRM_MODE_ENCODER_DPMST: return "DP-MST";
        case DRM_MODE_ENCODER_DPI: return "DPI";
        default: return "other";
    }
}

static void print_mode(const struct drm_mode_modeinfo *m, const char *prefix) {
    char name[33];
    memcpy(name, m->name, 32);
    name[32] = '\0';
    printf("%s name='%s' %ux%u @%u Hz clock=%u kHz flags=0x%x type=0x%x\n",
           prefix, name, m->hdisplay, m->vdisplay, m->vrefresh, m->clock, m->flags, m->type);
}

static void query_property(int fd, uint32_t prop_id, uint64_t value) {
    struct drm_mode_get_property p;
    memset(&p, 0, sizeof(p));
    p.prop_id = prop_id;
    if (probe(fd, DRM_IOCTL_MODE_GETPROPERTY, &p, "DRM_IOCTL_MODE_GETPROPERTY", "") == 0) {
        char name[33];
        memcpy(name, p.name, 32);
        name[32] = '\0';
        printf("    prop id=%" PRIu32 " name='%s' value=%" PRIu64
               " flags=0x%" PRIx32 " values=%" PRIu32 " enums=%" PRIu32 "\n",
               prop_id, name, value, p.flags, p.count_values, p.count_enum_blobs);
    }
}

static void query_connector(int fd, uint32_t connector_id) {
    struct drm_mode_get_connector first;
    struct drm_mode_modeinfo tmp_mode;
    memset(&first, 0, sizeof(first));
    memset(&tmp_mode, 0, sizeof(tmp_mode));
    first.connector_id = connector_id;
    /* Linux DRM says count_modes=1 + temporary mode avoids forced probing. */
    first.count_modes = 1;
    first.modes_ptr = (uintptr_t)&tmp_mode;

    printf("\nConnector %" PRIu32 "\n", connector_id);
    if (probe(fd, DRM_IOCTL_MODE_GETCONNECTOR, &first, "DRM_IOCTL_MODE_GETCONNECTOR counts", "") != 0) {
        return;
    }

    printf("  type=%" PRIu32 " (%s) type_id=%" PRIu32 " connection=%" PRIu32 " (%s)\n",
           first.connector_type, connector_type_name(first.connector_type), first.connector_type_id,
           first.connection, connection_name(first.connection));
    printf("  current_encoder=%" PRIu32 " mm=%ux%u subpixel=%" PRIu32 "\n",
           first.encoder_id, first.mm_width, first.mm_height, first.subpixel);
    printf("  counts modes=%" PRIu32 " props=%" PRIu32 " encoders=%" PRIu32 "\n",
           first.count_modes, first.count_props, first.count_encoders);

    uint32_t modes_n = first.count_modes;
    uint32_t props_n = first.count_props;
    uint32_t encoders_n = first.count_encoders;

    struct drm_mode_get_connector second = first;
    struct drm_mode_modeinfo *modes = xcalloc(modes_n, sizeof(*modes));
    uint32_t *props = xcalloc(props_n, sizeof(*props));
    uint64_t *prop_values = xcalloc(props_n, sizeof(*prop_values));
    uint32_t *encoders = xcalloc(encoders_n, sizeof(*encoders));

    second.count_modes = modes_n;
    second.count_props = props_n;
    second.count_encoders = encoders_n;
    second.modes_ptr = (uintptr_t)modes;
    second.props_ptr = (uintptr_t)props;
    second.prop_values_ptr = (uintptr_t)prop_values;
    second.encoders_ptr = (uintptr_t)encoders;

    if (probe(fd, DRM_IOCTL_MODE_GETCONNECTOR, &second, "DRM_IOCTL_MODE_GETCONNECTOR data", "") == 0) {
        uint32_t mode_count = second.count_modes < modes_n ? second.count_modes : modes_n;
        for (uint32_t i = 0; i < mode_count; i++) {
            print_mode(&modes[i], "  mode");
        }
        uint32_t prop_count = second.count_props < props_n ? second.count_props : props_n;
        for (uint32_t i = 0; i < prop_count; i++) {
            query_property(fd, props[i], prop_values[i]);
        }
        uint32_t encoder_count = second.count_encoders < encoders_n ? second.count_encoders : encoders_n;
        for (uint32_t i = 0; i < encoder_count; i++) {
            printf("  possible_encoder id=%" PRIu32 "\n", encoders[i]);
        }
    }

    free(modes);
    free(props);
    free(prop_values);
    free(encoders);
}

static void query_encoder(int fd, uint32_t encoder_id) {
    struct drm_mode_get_encoder e;
    memset(&e, 0, sizeof(e));
    e.encoder_id = encoder_id;
    printf("\nEncoder %" PRIu32 "\n", encoder_id);
    if (probe(fd, DRM_IOCTL_MODE_GETENCODER, &e, "DRM_IOCTL_MODE_GETENCODER", "") == 0) {
        printf("  type=%" PRIu32 " (%s) current_crtc=%" PRIu32
               " possible_crtcs=0x%" PRIx32 " possible_clones=0x%" PRIx32 "\n",
               e.encoder_type, encoder_type_name(e.encoder_type), e.crtc_id, e.possible_crtcs, e.possible_clones);
    }
}

static void query_crtc(int fd, uint32_t crtc_id, uint32_t index) {
    struct drm_mode_crtc c;
    memset(&c, 0, sizeof(c));
    c.crtc_id = crtc_id;
    printf("\nCRTC[%" PRIu32 "] %" PRIu32 "\n", index, crtc_id);
    if (probe(fd, DRM_IOCTL_MODE_GETCRTC, &c, "DRM_IOCTL_MODE_GETCRTC", "") == 0) {
        printf("  fb_id=%" PRIu32 " x=%" PRIu32 " y=%" PRIu32
               " gamma_size=%" PRIu32 " mode_valid=%" PRIu32 "\n",
               c.fb_id, c.x, c.y, c.gamma_size, c.mode_valid);
        if (c.mode_valid) print_mode(&c.mode, "  current_mode");
        printf("  original state read only; no CRTC restore/write attempted\n");
    }
}

static void print_format(uint32_t format, const char *prefix, uint32_t plane_id) {
    char f[5];
    f[0] = (char)(format & 0xff);
    f[1] = (char)((format >> 8) & 0xff);
    f[2] = (char)((format >> 16) & 0xff);
    f[3] = (char)((format >> 24) & 0xff);
    f[4] = '\0';
    printf("%s plane=%" PRIu32 " format=0x%08" PRIx32 " fourcc='%s'\n", prefix, plane_id, format, f);
}

static void query_plane(int fd, uint32_t plane_id) {
    struct drm_mode_get_plane first;
    memset(&first, 0, sizeof(first));
    first.plane_id = plane_id;
    first.count_format_types = 0;
    printf("\nPlane %" PRIu32 "\n", plane_id);
    if (probe(fd, DRM_IOCTL_MODE_GETPLANE, &first, "DRM_IOCTL_MODE_GETPLANE counts", "") != 0) return;

    printf("  current_crtc=%" PRIu32 " current_fb=%" PRIu32
           " possible_crtcs=0x%" PRIx32 " count_formats=%" PRIu32 "\n",
           first.crtc_id, first.fb_id, first.possible_crtcs, first.count_format_types);

    uint32_t count = first.count_format_types;
    uint32_t *formats = xcalloc(count, sizeof(*formats));
    struct drm_mode_get_plane second = first;
    second.format_type_ptr = (uintptr_t)formats;
    second.count_format_types = count;
    if (probe(fd, DRM_IOCTL_MODE_GETPLANE, &second, "DRM_IOCTL_MODE_GETPLANE formats", "") == 0) {
        uint32_t n = second.count_format_types < count ? second.count_format_types : count;
        for (uint32_t i = 0; i < n; i++) print_format(formats[i], "  supported_format", plane_id);
    }
    free(formats);
}

static void query_capabilities(int fd) {
    static const struct { uint64_t cap; const char *name; } caps[] = {
        { DRM_CAP_DUMB_BUFFER, "DUMB_BUFFER" },
        { DRM_CAP_DUMB_PREFERRED_DEPTH, "DUMB_PREFERRED_DEPTH" },
        { DRM_CAP_DUMB_PREFER_SHADOW, "DUMB_PREFER_SHADOW" },
        { DRM_CAP_PRIME, "PRIME" },
        { DRM_CAP_TIMESTAMP_MONOTONIC, "TIMESTAMP_MONOTONIC" },
        { DRM_CAP_ASYNC_PAGE_FLIP, "ASYNC_PAGE_FLIP" },
        { DRM_CAP_CURSOR_WIDTH, "CURSOR_WIDTH" },
        { DRM_CAP_CURSOR_HEIGHT, "CURSOR_HEIGHT" },
        { DRM_CAP_ADDFB2_MODIFIERS, "ADDFB2_MODIFIERS" },
        { DRM_CAP_PAGE_FLIP_TARGET, "PAGE_FLIP_TARGET" },
        { DRM_CAP_CRTC_IN_VBLANK_EVENT, "CRTC_IN_VBLANK_EVENT" },
        { DRM_CAP_SYNCOBJ, "SYNCOBJ" },
        { DRM_CAP_SYNCOBJ_TIMELINE, "SYNCOBJ_TIMELINE" },
        { DRM_CAP_ATOMIC_ASYNC_PAGE_FLIP, "ATOMIC_ASYNC_PAGE_FLIP" },
    };

    printf("\nCapabilities\n");
    for (size_t i = 0; i < sizeof(caps) / sizeof(caps[0]); i++) {
        struct drm_get_cap c;
        memset(&c, 0, sizeof(c));
        c.capability = caps[i].cap;
        errno = 0;
        int rc = ioctl(fd, DRM_IOCTL_GET_CAP, &c);
        int err = errno;
        if (rc == 0) printf("  %-28s value=%" PRIu64 "\n", caps[i].name, c.value);
        else printf("  %-28s ret=%d errno=%d (%s; name=%s) strerror='%s'\n",
                    caps[i].name, rc, err, errno_name(err), errno_name(err), strerror(err));
    }
}

int main(void) {
    printf("=== diag-readonly: documented read-only DRM probing ===\n");
    printf("device=%s open=O_RDONLY; no display modeset; no writes\n", DEVICE);

    errno = 0;
    int fd = open(DEVICE, O_RDONLY | O_CLOEXEC);
    if (fd < 0) {
        int err = errno;
        printf("open failed ret=-1 errno=%d (%s; name=%s) strerror='%s'\n",
               err, errno_name(err), errno_name(err), strerror(err));
        return 1;
    }

    struct drm_version version;
    char name[128], date[128], desc[256];
    memset(&version, 0, sizeof(version));
    memset(name, 0, sizeof(name));
    memset(date, 0, sizeof(date));
    memset(desc, 0, sizeof(desc));
    version.name_len = sizeof(name);
    version.name = name;
    version.date_len = sizeof(date);
    version.date = date;
    version.desc_len = sizeof(desc);
    version.desc = desc;
    if (probe(fd, DRM_IOCTL_VERSION, &version, "DRM_IOCTL_VERSION", "") == 0) {
        printf("  driver='%s' version=%d.%d.%d date='%s' desc='%s'\n",
               name, version.version_major, version.version_minor, version.version_patchlevel, date, desc);
    }

    query_capabilities(fd);

    struct drm_mode_card_res res;
    memset(&res, 0, sizeof(res));
    printf("\nResources\n");
    if (probe(fd, DRM_IOCTL_MODE_GETRESOURCES, &res, "DRM_IOCTL_MODE_GETRESOURCES counts", "") == 0) {
        printf("  fbs=%" PRIu32 " crtcs=%" PRIu32 " connectors=%" PRIu32 " encoders=%" PRIu32 "\n",
               res.count_fbs, res.count_crtcs, res.count_connectors, res.count_encoders);
        printf("  min=%ux%u max=%ux%u\n", res.min_width, res.min_height, res.max_width, res.max_height);

        uint32_t *fbs = xcalloc(res.count_fbs, sizeof(*fbs));
        uint32_t *crtcs = xcalloc(res.count_crtcs, sizeof(*crtcs));
        uint32_t *connectors = xcalloc(res.count_connectors, sizeof(*connectors));
        uint32_t *encoders = xcalloc(res.count_encoders, sizeof(*encoders));
        uint32_t count_fbs = res.count_fbs;
        uint32_t count_crtcs = res.count_crtcs;
        uint32_t count_connectors = res.count_connectors;
        uint32_t count_encoders = res.count_encoders;

        memset(&res, 0, sizeof(res));
        res.count_fbs = count_fbs;
        res.count_crtcs = count_crtcs;
        res.count_connectors = count_connectors;
        res.count_encoders = count_encoders;
        res.fb_id_ptr = (uintptr_t)fbs;
        res.crtc_id_ptr = (uintptr_t)crtcs;
        res.connector_id_ptr = (uintptr_t)connectors;
        res.encoder_id_ptr = (uintptr_t)encoders;

        if (probe(fd, DRM_IOCTL_MODE_GETRESOURCES, &res, "DRM_IOCTL_MODE_GETRESOURCES data", "") == 0) {
            uint32_t fb_n = res.count_fbs < count_fbs ? res.count_fbs : count_fbs;
            uint32_t crtc_n = res.count_crtcs < count_crtcs ? res.count_crtcs : count_crtcs;
            uint32_t connector_n = res.count_connectors < count_connectors ? res.count_connectors : count_connectors;
            uint32_t encoder_n = res.count_encoders < count_encoders ? res.count_encoders : count_encoders;

            printf("  fb ids:");
            for (uint32_t i = 0; i < fb_n; i++) printf(" %" PRIu32, fbs[i]);
            printf("\n");

            for (uint32_t i = 0; i < crtc_n; i++) query_crtc(fd, crtcs[i], i);
            for (uint32_t i = 0; i < connector_n; i++) query_connector(fd, connectors[i]);
            for (uint32_t i = 0; i < encoder_n; i++) query_encoder(fd, encoders[i]);
        }

        free(fbs);
        free(crtcs);
        free(connectors);
        free(encoders);
    }

    printf("\nPlane resources\n");
    struct drm_mode_get_plane_res plane_res;
    memset(&plane_res, 0, sizeof(plane_res));
    if (probe(fd, DRM_IOCTL_MODE_GETPLANERESOURCES, &plane_res, "DRM_IOCTL_MODE_GETPLANERESOURCES counts", "") == 0) {
        printf("  count_planes=%" PRIu32 "\n", plane_res.count_planes);
        uint32_t count = plane_res.count_planes;
        uint32_t *plane_ids = xcalloc(count, sizeof(*plane_ids));
        memset(&plane_res, 0, sizeof(plane_res));
        plane_res.count_planes = count;
        plane_res.plane_id_ptr = (uintptr_t)plane_ids;
        if (probe(fd, DRM_IOCTL_MODE_GETPLANERESOURCES, &plane_res, "DRM_IOCTL_MODE_GETPLANERESOURCES data", "") == 0) {
            uint32_t n = plane_res.count_planes < count ? plane_res.count_planes : count;
            for (uint32_t i = 0; i < n; i++) query_plane(fd, plane_ids[i]);
        }
        free(plane_ids);
    }

    printf("\nSysfs driver/module names (read-only)\n");
    char buf[256];
    FILE *f = fopen("/sys/class/drm/card0/device/driver/module/name", "r");
    if (f) {
        if (fgets(buf, sizeof(buf), f)) printf("  driver_module='%s'", buf);
        else printf("  driver_module read failed errno=%d (%s)\n", errno, strerror(errno));
        fclose(f);
    } else {
        printf("  driver_module unavailable errno=%d (%s; name=%s)\n", errno, errno_name(errno), errno_name(errno));
        printf("  errno_string='%s'\n", strerror(errno));
    }

    close(fd);
    printf("\nDone. No output state changed.\n");
    return 0;
}
