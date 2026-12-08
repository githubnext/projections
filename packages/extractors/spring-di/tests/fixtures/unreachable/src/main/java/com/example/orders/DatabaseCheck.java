package com.example.orders;

import java.sql.Connection;
import java.sql.SQLException;
import java.util.Date;
import javax.sql.DataSource;
import org.springframework.stereotype.Component;

/** Connects to the database while it is created, as a client that checks its connection when it starts does. */
@Component
public class DatabaseCheck {
    public DatabaseCheck(DataSource dataSource) throws SQLException {
        try (Connection connection = dataSource.getConnection()) {
            connection.isValid(1);
        }
    }

    /** A deprecated API, so javac warns about it (build.gradle enables deprecation lint) unless spring-di quiets it. */
    int year() {
        return new Date().getYear();
    }
}
