package com.example.shop;

import java.lang.reflect.Proxy;
import org.springframework.aop.support.AopUtils;
import org.springframework.context.annotation.Configuration;
import org.springframework.util.Assert;
import org.springframework.web.servlet.config.annotation.PathMatchConfigurer;
import org.springframework.web.servlet.config.annotation.WebMvcConfigurer;

/** Gives {@link OrdersController} a prefix, and has Spring create the proxied controllers before it maps any. */
@Configuration
class Web implements WebMvcConfigurer {
    Web(ReportsApi reports, MailController mail) {
        Assert.state(Proxy.isProxyClass(reports.getClass()), "ReportsController has no JDK proxy");
        Assert.state(AopUtils.isCglibProxy(mail), "MailController has no CGLIB proxy");
    }

    @Override
    public void configurePathMatch(PathMatchConfigurer configurer) {
        configurer.addPathPrefix("/api", type -> type == OrdersController.class);
    }
}
