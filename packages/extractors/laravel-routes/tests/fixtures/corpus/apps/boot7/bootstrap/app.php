<?php
return Application::configure()->withRouting(using: function () { require base_path('routes/x.php'); })->create();
